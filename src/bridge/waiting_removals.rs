use std::num::NonZeroU64;

use super::disabled::Feature;
use super::{Action, Core, Part, PlayerUuid, sync_reasons};

// The roles that wait to leave: those of unlinked members and those that the bridge no longer
// manages, until the bot has Manage Roles, those that a running sync run takes, until it ends, and
// those that a stopped sync run did not take from the members that it did not reach.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WaitingRemovals {
    // The roles that the bridge no longer manages, which leave the linked members only.
    pub dropped: Vec<NonZeroU64>,
    // Each Discord member with the roles that leave them, and the player of the removed link, or
    // none for the roles that the bridge no longer manages.
    pub members: Vec<(NonZeroU64, Vec<NonZeroU64>, Option<PlayerUuid>)>,
}

// Only this module changes the waiting removals. Their rows are public in `WaitingRemovals`,
// which the store reads and writes, so the field here is private.
pub(super) struct WaitingRemovalState {
    kept: WaitingRemovals,
}

impl WaitingRemovalState {
    pub(super) fn new(kept: WaitingRemovals) -> Self {
        Self { kept }
    }

    pub(super) fn keep_member_roles(
        &mut self,
        member: NonZeroU64,
        roles: Vec<NonZeroU64>,
        unlinked: Option<PlayerUuid>,
    ) {
        self.kept.members.push((member, roles, unlinked));
    }

    // Whether one of the roles did not wait before.
    pub(super) fn keep_dropped(&mut self, dropped: &[NonZeroU64]) -> bool {
        let before = self.kept.dropped.len();
        for role in dropped {
            if !self.kept.dropped.contains(role) {
                self.kept.dropped.push(*role);
            }
        }
        self.kept.dropped.len() != before
    }

    // Whether one of the roles waited.
    pub(super) fn forget_dropped(&mut self, dropped: &[NonZeroU64]) -> bool {
        let before = self.kept.dropped.len();
        self.kept.dropped.retain(|role| !dropped.contains(role));
        self.kept.dropped.len() != before
    }

    // Whether a role waited.
    pub(super) fn forget_all_dropped(&mut self) -> bool {
        !std::mem::take(&mut self.kept.dropped).is_empty()
    }

    // The save, if a removal waited.
    pub(super) fn forget(&mut self) -> Option<Part> {
        let before = std::mem::take(&mut self.kept);
        (before != WaitingRemovals::default())
            .then(|| Part::WaitingRoleRemovals(WaitingRemovals::default()))
    }
}

impl Core {
    // After a restart, the bot's access counts as allowed until Discord sends it, and a removal
    // that Discord refuses is lost.
    fn removals_go(&self) -> bool {
        self.access().known() && self.can_run(Feature::RoleSync)
    }

    // Once the bot has Manage Roles, each member's waiting roles leave, and the roles that the
    // bridge no longer manages join `dropped`, which leaves the linked members. Those stay
    // waiting until the sync that removes them ends, so a restart before then keeps them. A
    // member's role above the bot's stays waiting until the bot's role moves above it, and a
    // deleted role leaves no one.
    pub(super) fn take_waiting_removals(&mut self, dropped: &mut Vec<NonZeroU64>) -> Vec<Action> {
        if !self.removals_go() || self.waiting_removals.kept == WaitingRemovals::default() {
            return Vec::new();
        }
        let carried = self.run_dropped().to_vec();
        let reach = self.bot_reach();
        let (mut members, mut stay) = (Vec::new(), Vec::new());
        for (member, roles, unlinked) in &self.waiting_removals.kept.members {
            let (go, wait): (Vec<_>, Vec<_>) = (roles.iter())
                .filter(|&&role| !reach.deleted(role))
                .partition(|&&role| reach.can_change(role));
            if !go.is_empty() {
                members.push((*member, go, *unlinked));
            }
            if !wait.is_empty() {
                stay.push((*member, wait, *unlinked));
            }
        }
        let waiting = &mut self.waiting_removals.kept;
        for role in &waiting.dropped {
            if !dropped.contains(role) && !carried.contains(role) {
                dropped.push(*role);
            }
        }
        if stay == waiting.members {
            return Vec::new();
        }
        waiting.members = stay;
        let mut actions: Vec<Action> = (members.into_iter())
            .map(|(member, remove, unlinked)| {
                let reason = match unlinked {
                    Some(uuid) => {
                        self.role_queue.unlinked.insert(member, uuid);
                        sync_reasons::unlinked(&self.shown_name(&uuid))
                    }
                    None => sync_reasons::NO_LONGER_MANAGED.into(),
                };
                Action::sync_roles(member, Vec::new(), remove, None, reason)
            })
            .collect();
        actions.push(self.save_waiting_removals());
        actions
    }

    // Discord's first access after a restart can show Manage Roles already, which changes no
    // access, so the removals kept from before the restart go here.
    pub(super) fn send_kept_removals(&mut self) -> Vec<Action> {
        let mut dropped = Vec::new();
        let mut actions = self.take_waiting_removals(&mut dropped);
        if !dropped.is_empty() {
            actions.extend(self.resync_all(&dropped));
        }
        actions
    }

    pub(super) fn save_waiting_removals(&self) -> Action {
        Action::Save(Part::WaitingRoleRemovals(
            self.waiting_removals.kept.clone(),
        ))
    }

    // Without Manage Roles, the removals of a waiting sync wait for it, as new ones do. Once the
    // bot has it, a linked member syncs again, which takes the managed roles, so only the other
    // roles wait, such as the join roles of a member who left the guild.
    pub(super) fn keep_removals(&mut self, job: &Action) -> bool {
        let Action::SyncRoles { member, remove, .. } = job else {
            return false;
        };
        if self.can_run(Feature::RoleSync) {
            return false;
        }
        let linked = self.links.of_discord(*member).is_some();
        // An unlink after the loss already keeps the member's managed roles.
        let kept: Vec<NonZeroU64> = (self.waiting_removals.kept.members.iter())
            .filter(|(waiting, ..)| waiting == member)
            .flat_map(|(_, roles, _)| roles.iter().copied())
            .collect();
        let roles: Vec<NonZeroU64> = (remove.iter().copied())
            .filter(|role| !kept.contains(role))
            .filter(|&role| {
                !linked || !self.settings.managed_roles().any(|managed| managed == role)
            })
            .collect();
        if roles.is_empty() {
            return false;
        }
        let unlinked = self.role_queue.unlinked.get(member).copied();
        self.waiting_removals
            .keep_member_roles(*member, roles, unlinked);
        true
    }
}
