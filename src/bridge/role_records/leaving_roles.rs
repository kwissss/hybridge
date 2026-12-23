use std::num::NonZeroU64;

use super::RoleRecords;
use crate::bridge::disabled::Feature;
use crate::bridge::role_queue::Pending;
use crate::bridge::{Action, Core, Link, Part, PlayerUuid, sync_reasons};

// The leaving roles of the members, and the dropped roles that join them.
impl RoleRecords {
    // Whether one of the roles did not leave the member before. The others keep their reason.
    pub(in crate::bridge) fn keep_member_roles(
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
        let entry = (self.leaving.members.iter_mut())
            .find(|(of, _, player)| (*of, *player) == (member, unlinked));
        match entry {
            Some((_, roles, _)) => roles.extend(new),
            None => self.leaving.members.push((member, new, unlinked)),
        }
        true
    }

    pub(in crate::bridge) fn unsaved(&self) -> bool {
        self.leaving != self.saved_leaving
    }

    pub(in crate::bridge) fn leaving_roles(
        &self,
        member: NonZeroU64,
    ) -> impl Iterator<Item = NonZeroU64> {
        (self.leaving.members.iter())
            .filter(move |(of, ..)| *of == member)
            .flat_map(|(_, roles, _)| roles.iter().copied())
    }

    pub(in crate::bridge) fn leaves(&self, member: NonZeroU64, role: NonZeroU64) -> bool {
        self.leaving_roles(member).any(|leaving| leaving == role)
    }

    // Whether one of the roles did not wait before.
    pub(in crate::bridge) fn keep_dropped(&mut self, dropped: &[NonZeroU64]) -> bool {
        let before = self.leaving.dropped.len();
        for role in dropped {
            if !self.leaving.dropped.contains(role) {
                self.leaving.dropped.push(*role);
            }
        }
        self.leaving.dropped.len() != before
    }

    // Whether one of the roles waited.
    pub(in crate::bridge) fn forget_dropped(&mut self, dropped: &[NonZeroU64]) -> bool {
        let before = self.leaving.dropped.len();
        self.leaving.dropped.retain(|role| !dropped.contains(role));
        self.leaving.dropped.len() != before
    }

    pub(in crate::bridge) fn dropped(&self) -> &[NonZeroU64] {
        &self.leaving.dropped
    }

    // Whether one of the roles was leaving.
    pub(in crate::bridge) fn forget_member_roles(
        &mut self,
        gone: impl Fn(NonZeroU64, NonZeroU64) -> bool,
    ) -> bool {
        let mut forgot = false;
        for (member, roles, _) in &mut self.leaving.members {
            let before = roles.len();
            roles.retain(|&role| !gone(*member, role));
            forgot |= roles.len() != before;
        }
        self.leaving
            .members
            .retain(|(_, roles, _)| !roles.is_empty());
        self.failed.retain(|&(member, role)| !gone(member, role));
        forgot
    }

    // A refused role waits for the end of its refusal instead of a full sync.
    pub(in crate::bridge) fn removal_answered(
        &mut self,
        member: NonZeroU64,
        role: NonZeroU64,
        failed: bool,
    ) {
        self.failed.retain(|&removal| removal != (member, role));
        if failed && self.leaves(member, role) {
            self.failed.push((member, role));
        }
    }

    // A full sync also takes the roles that failed before. One that has to wait for the member
    // list goes once the list shows where the player is.
    pub(in crate::bridge) fn try_failed_again(&mut self) {
        self.failed.clear();
    }

    // A role sync run is a full sync for each member that it reaches.
    pub(in crate::bridge) fn try_member_again(&mut self, member: NonZeroU64) {
        self.failed.retain(|&(of, _)| of != member);
    }

    // The role sync queue knows the removals of this event now.
    pub(in crate::bridge) fn removals_queued(&mut self) {
        self.unqueued.clear();
    }
}

impl Core {
    // After a restart, the bot's access counts as allowed until Discord sends it.
    fn removals_go(&self) -> bool {
        self.access().known() && self.can_run(Feature::RoleSync)
    }

    // The leaving roles that end without a removal: a deleted role leaves no one, and a link gives
    // its member the role again. A join role ends only with the sync of its link, one of these,
    // and while it counts as given. Another one stays until Discord confirms that the sync gave it,
    // because the member can still have it from an earlier link. The answer holds the join roles
    // that ended, which the sync gives once more.
    pub(in crate::bridge) fn end_removals(
        &mut self,
        links: &[Link],
    ) -> (Vec<(NonZeroU64, NonZeroU64)>, Vec<Action>) {
        let reach = self.bot_reach();
        let mut again = Vec::new();
        let mut ended = Vec::new();
        for (member, roles, _) in &self.role_records.leaving.members {
            let link = self.links.of_discord(*member);
            for &role in roles {
                let given = link.filter(|link| self.link_gives(link, role) == Some(true));
                let ends = match given {
                    _ if reach.deleted(role) => true,
                    None => false,
                    Some(link) if self.gives_as_join_role(link, role) => {
                        let ends = links.contains(link)
                            && self.role_records.given.contains(&(link.uuid, role));
                        if ends {
                            again.push((*member, role));
                        }
                        ends
                    }
                    Some(_) => true,
                };
                if ends {
                    ended.push((*member, role));
                }
            }
        }
        let forgot =
            (self.role_records).forget_member_roles(|member, role| ended.contains(&(member, role)));
        let mut saves = Vec::new();
        if forgot && self.role_records.unsaved() {
            saves.push(self.save_waiting_removals());
        }
        (again, saves)
    }

    // Before the bridge knows whether a linked member is in the guild, their link may still give
    // the role, so it waits for the member list. The sync of a link that gives it ends the removal.
    fn removal_goes(&self, member: NonZeroU64, role: NonZeroU64) -> bool {
        let records = &self.role_records;
        self.bot_reach().can_change_for(member, role)
            && self.role_queue.pending(member, role) != Some(Pending::Take)
            && !records.unqueued.contains(&(member, role))
            && !records.failed.contains(&(member, role))
            && (self.links.of_discord(member))
                .is_none_or(|link| self.link_gives(link, role) == Some(false))
    }

    // Once the bot has Manage Roles, each member's leaving roles go, and the roles that the
    // bridge no longer manages join `dropped`, which leaves the linked members. A role above the
    // bot's stays until the bot's role moves above it. Discord's answer ends each of them, so a
    // restart before it takes the role again.
    pub(in crate::bridge) fn take_waiting_removals(
        &mut self,
        dropped: &mut Vec<NonZeroU64>,
    ) -> Vec<Action> {
        if !self.removals_go() {
            return Vec::new();
        }
        let (_, mut actions) = self.end_removals(&[]);
        let carried = self.run_dropped();
        for &role in &self.role_records.leaving.dropped {
            // An admin can set a dropped role again while it waits.
            let managed = self.settings.managed_roles().any(|managed| managed == role);
            if !managed && !dropped.contains(&role) && !carried.contains(&role) {
                dropped.push(role);
            }
        }
        let mut unqueued = Vec::new();
        for (member, roles, unlinked) in &self.role_records.leaving.members {
            let remove: Vec<NonZeroU64> = (roles.iter().copied())
                .filter(|&role| self.removal_goes(*member, role))
                .collect();
            if remove.is_empty() {
                continue;
            }
            unqueued.extend(remove.iter().map(|role| (*member, *role)));
            let join_roles = self.settings.join_roles();
            let link = (self.links.of_discord(*member))
                .filter(|_| remove.iter().all(|role| join_roles.contains(role)));
            let reason = match (unlinked, link) {
                (None, Some(link)) => self.membership_reason(link.uuid),
                (Some(uuid), _) => sync_reasons::unlinked(&self.shown_name(uuid)),
                (None, None) => sync_reasons::NO_LONGER_MANAGED.into(),
            };
            let job = Action::sync_roles(*member, Vec::new(), remove, None, reason);
            actions.push(job);
        }
        self.role_records.unqueued.extend(unqueued);
        actions
    }

    // The leaving roles of a linked member that go with the next sync of their link.
    pub(in crate::bridge) fn removals_with_sync(&self, member: NonZeroU64) -> Vec<NonZeroU64> {
        if !self.removals_go() {
            return Vec::new();
        }
        (self.role_records.leaving_roles(member))
            .filter(|&role| self.removal_goes(member, role))
            .collect()
    }

    // Before the first role job of a full sync that takes these roles, each linked member gets
    // them as leaving roles of their own, so each answer ends its own.
    pub(in crate::bridge) fn keep_dropped_for_links(&mut self, dropped: &[NonZeroU64]) -> Action {
        self.role_records.forget_dropped(dropped);
        for link in self.links.all() {
            (self.role_records).keep_member_roles(link.discord, dropped, None);
        }
        self.save_waiting_removals()
    }

    // Discord's first access after a restart can show Manage Roles already, which changes no
    // access, so the removals kept from before the restart go here.
    pub(in crate::bridge) fn send_kept_removals(&mut self) -> Vec<Action> {
        let mut dropped = Vec::new();
        let mut actions = self.take_waiting_removals(&mut dropped);
        if !dropped.is_empty() {
            actions.extend(self.resync_all(&dropped));
        }
        actions
    }

    pub(in crate::bridge) fn save_waiting_removals(&mut self) -> Action {
        self.role_records.saved_leaving = self.role_records.leaving.clone();
        Action::Save(Part::WaitingRoleRemovals(
            self.role_records.saved_leaving.clone(),
        ))
    }

    // Without Manage Roles, the removals of a waiting sync wait for it, as new ones do. Once the
    // bot has it, a linked member syncs again, which takes the managed roles, so only the other
    // roles wait, such as the join roles of a member who left the guild.
    pub(in crate::bridge) fn keep_removals(&mut self, job: &Action) -> Option<Action> {
        let Action::SyncRoles { member, remove, .. } = job else {
            return None;
        };
        if self.can_run(Feature::RoleSync) {
            return None;
        }
        let linked = self.links.of_discord(*member).is_some();
        let records = &self.role_records;
        let roles: Vec<NonZeroU64> = (remove.iter().copied())
            .filter(|&role| {
                !records.leaves(*member, role) && !records.leaving.dropped.contains(&role)
            })
            .filter(|&role| {
                !linked || !self.settings.managed_roles().any(|managed| managed == role)
            })
            .collect();
        self.role_records.keep_member_roles(*member, &roles, None);
        (self.role_records.unsaved()).then(|| self.save_waiting_removals())
    }
}
