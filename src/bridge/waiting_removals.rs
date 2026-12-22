use std::num::NonZeroU64;

use super::disabled::Feature;
use super::role_queue::Pending;
use super::{Action, Core, Part, PlayerUuid, sync_reasons};

// The leaving roles: the roles that the bridge must still take from members, kept until Discord
// confirms that they are gone, they are deleted, or the member is not on the server.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WaitingRemovals {
    // The roles that the bridge no longer manages and that must leave every linked member, until
    // a sync run ends. A member who still has one then is in `members`.
    pub dropped: Vec<NonZeroU64>,
    // Each Discord member with the roles that leave them, and the player of the removed link, or
    // none for the roles that the bridge no longer manages.
    pub members: Vec<(NonZeroU64, Vec<NonZeroU64>, Option<PlayerUuid>)>,
}

// Only this module changes the waiting removals. Their rows are public in `WaitingRemovals`,
// which the store reads and writes, so the field here is private.
pub(super) struct WaitingRemovalState {
    kept: WaitingRemovals,
    // The leaving roles of members that failed, by member and role. They go again only with a
    // full sync.
    failed: Vec<(NonZeroU64, NonZeroU64)>,
    // The removals that this event made, which the role sync queue does not know yet.
    unqueued: Vec<(NonZeroU64, NonZeroU64)>,
}

impl WaitingRemovalState {
    pub(super) fn new(kept: WaitingRemovals) -> Self {
        Self {
            kept,
            failed: Vec::new(),
            unqueued: Vec::new(),
        }
    }

    // Whether one of the roles did not leave the member before. The others keep their reason.
    pub(super) fn keep_member_roles(
        &mut self,
        member: NonZeroU64,
        roles: &[NonZeroU64],
        unlinked: Option<PlayerUuid>,
    ) -> bool {
        let mut new: Vec<NonZeroU64> = Vec::new();
        for role in roles {
            if !self.leaves(member, *role) && !new.contains(role) {
                new.push(*role);
            }
        }
        if new.is_empty() {
            return false;
        }
        let entry = (self.kept.members.iter_mut())
            .find(|(of, _, player)| (*of, *player) == (member, unlinked));
        match entry {
            Some((_, roles, _)) => roles.extend(new),
            None => self.kept.members.push((member, new, unlinked)),
        }
        true
    }

    fn leaves(&self, member: NonZeroU64, role: NonZeroU64) -> bool {
        (self.kept.members.iter()).any(|(of, roles, _)| *of == member && roles.contains(&role))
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

    pub(super) fn dropped(&self) -> &[NonZeroU64] {
        &self.kept.dropped
    }

    // Whether one of the roles was leaving.
    pub(super) fn forget_member_roles(
        &mut self,
        gone: impl Fn(NonZeroU64, NonZeroU64) -> bool,
    ) -> bool {
        let mut forgot = false;
        for (member, roles, _) in &mut self.kept.members {
            let before = roles.len();
            roles.retain(|&role| !gone(*member, role));
            forgot |= roles.len() != before;
        }
        self.kept.members.retain(|(_, roles, _)| !roles.is_empty());
        self.failed.retain(|&(member, role)| !gone(member, role));
        forgot
    }

    // A refused role waits for the end of its refusal instead of a full sync.
    pub(super) fn removal_answered(&mut self, member: NonZeroU64, role: NonZeroU64, failed: bool) {
        self.failed.retain(|&removal| removal != (member, role));
        if failed && self.leaves(member, role) {
            self.failed.push((member, role));
        }
    }

    // The role sync queue knows the removals of this event now.
    pub(super) fn removals_queued(&mut self) {
        self.unqueued.clear();
    }

    // The save, if a removal waited.
    pub(super) fn forget(&mut self) -> Option<Part> {
        let before = std::mem::replace(self, Self::new(WaitingRemovals::default()));
        (before.kept != WaitingRemovals::default())
            .then(|| Part::WaitingRoleRemovals(WaitingRemovals::default()))
    }
}

// Which leaving roles go.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Try {
    // A full sync also takes the roles that failed before.
    All,
    // Only the roles that no request tried yet, such as those that waited for Manage Roles.
    New,
}

impl Core {
    // After a restart, the bot's access counts as allowed until Discord sends it.
    fn removals_go(&self) -> bool {
        self.access().known() && self.can_run(Feature::RoleSync)
    }

    // Whether a member's leaving role ended without a removal: a deleted role leaves no one, or a
    // link gives the member the role again.
    pub(super) fn forget_ended_removals(&mut self) -> bool {
        let reach = self.bot_reach();
        let ended: Vec<(NonZeroU64, NonZeroU64)> = (self.waiting_removals.kept.members.iter())
            .flat_map(|(member, roles, _)| roles.iter().map(|role| (*member, *role)))
            .filter(|&(member, role)| {
                let link = self.links.of_discord(member);
                reach.deleted(role)
                    || link.is_some_and(|link| self.link_gives(link, role) == Some(true))
            })
            .collect();
        (self.waiting_removals).forget_member_roles(|member, role| ended.contains(&(member, role)))
    }

    // Before the bridge knows whether a linked member is in the guild, their link may still give
    // the role, so it waits for the member list.
    fn removal_goes(&self, member: NonZeroU64, role: NonZeroU64, tries: Try) -> bool {
        let waiting = &self.waiting_removals;
        self.bot_reach().can_change_for(member, role)
            && self.role_queue.pending(member, role) != Some(Pending::Take)
            && !waiting.unqueued.contains(&(member, role))
            && (tries == Try::All || !waiting.failed.contains(&(member, role)))
            && (self.links.of_discord(member))
                .is_none_or(|link| self.link_gives(link, role).is_some())
    }

    // Once the bot has Manage Roles, each member's leaving roles go, and the roles that the
    // bridge no longer manages join `dropped`, which leaves the linked members. A role above the
    // bot's stays until the bot's role moves above it. Discord's answer ends each of them, so a
    // restart before it takes the role again.
    pub(super) fn take_waiting_removals(
        &mut self,
        dropped: &mut Vec<NonZeroU64>,
        tries: Try,
    ) -> Vec<Action> {
        if !self.removals_go() {
            return Vec::new();
        }
        let mut actions = Vec::new();
        if self.forget_ended_removals() {
            actions.push(self.save_waiting_removals());
        }
        let carried = self.run_dropped();
        for &role in &self.waiting_removals.kept.dropped {
            // An admin can set a dropped role again while it waits.
            let managed = self.settings.managed_roles().any(|managed| managed == role);
            if !managed && !dropped.contains(&role) && !carried.contains(&role) {
                dropped.push(role);
            }
        }
        let mut unqueued = Vec::new();
        for (member, roles, unlinked) in &self.waiting_removals.kept.members {
            let remove: Vec<NonZeroU64> = (roles.iter().copied())
                .filter(|&role| self.removal_goes(*member, role, tries))
                .collect();
            if remove.is_empty() {
                continue;
            }
            unqueued.extend(remove.iter().map(|role| (*member, *role)));
            let reason = match unlinked {
                Some(uuid) => sync_reasons::unlinked(&self.shown_name(uuid)),
                None => sync_reasons::NO_LONGER_MANAGED.into(),
            };
            let job = Action::sync_roles(*member, Vec::new(), remove, None, reason);
            actions.push(job);
        }
        self.waiting_removals.unqueued.extend(unqueued);
        actions
    }

    // The leaving roles of a linked member that go with the next sync of their link.
    pub(super) fn removals_with_sync(&self, member: NonZeroU64) -> Vec<NonZeroU64> {
        if !self.removals_go() {
            return Vec::new();
        }
        (self.waiting_removals.kept.members.iter())
            .filter(|(of, ..)| *of == member)
            .flat_map(|(_, roles, _)| roles.iter().copied())
            .filter(|&role| self.removal_goes(member, role, Try::New))
            .collect()
    }

    // Before the first role job of a full sync that takes these roles, each linked member gets
    // them as leaving roles of their own, so each answer ends its own.
    pub(super) fn keep_dropped_for_links(&mut self, dropped: &[NonZeroU64]) -> Action {
        self.waiting_removals.forget_dropped(dropped);
        for link in self.links.all() {
            (self.waiting_removals).keep_member_roles(link.discord, dropped, None);
        }
        self.save_waiting_removals()
    }

    // Discord's first access after a restart can show Manage Roles already, which changes no
    // access, so the removals kept from before the restart go here.
    pub(super) fn send_kept_removals(&mut self) -> Vec<Action> {
        let mut dropped = Vec::new();
        let mut actions = self.take_waiting_removals(&mut dropped, Try::New);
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
        let waiting = &self.waiting_removals;
        let roles: Vec<NonZeroU64> = (remove.iter().copied())
            .filter(|&role| !waiting.leaves(*member, role) && !waiting.kept.dropped.contains(&role))
            .filter(|&role| {
                !linked || !self.settings.managed_roles().any(|managed| managed == role)
            })
            .collect();
        if roles.is_empty() {
            return false;
        }
        self.waiting_removals
            .keep_member_roles(*member, &roles, None);
        true
    }
}
