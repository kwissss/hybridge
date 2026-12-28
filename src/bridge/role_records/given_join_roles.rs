use std::num::NonZeroU64;

use super::RoleRecords;
use crate::bridge::member_list::Membership;
use crate::bridge::member_sync::Pending;
use crate::bridge::{Action, Core, Link, Part, PlayerUuid};

// Which join roles a sync gives, which ones count as given, and when they leave.
impl Core {
    // The role syncs of the links, with roles that the bridge no longer manages taken too, and
    // one save of the given join roles if the bridge forgot one.
    pub(in crate::bridge) fn sync_links(
        &mut self,
        links: &[Link],
        dropped: &[NonZeroU64],
    ) -> Vec<Action> {
        let (again, mut actions) = self.end_removals(links);
        for link in links {
            actions.extend(self.link_sync(link, dropped, &again));
        }
        actions.extend(self.save_given_join_roles());
        actions
    }

    // `again` holds given join roles that go once more, by member and role.
    pub(in crate::bridge) fn new_join_roles(
        &self,
        link: &Link,
        again: &[(NonZeroU64, NonZeroU64)],
    ) -> Vec<NonZeroU64> {
        (self.settings.join_roles().iter().copied())
            .filter(|&role| {
                !self.has_join_role(link, role) || again.contains(&(link.discord, role))
            })
            .collect()
    }

    // A join role goes only to a player whom the bridge found in the guild.
    pub(in crate::bridge) fn gives_as_join_role(&self, link: &Link, role: NonZeroU64) -> bool {
        self.settings.join_roles().contains(&role) && self.membership(link.uuid) == Membership::In
    }

    // Whether the member has a join role from the bridge that is not leaving yet. Then all the
    // join roles leave, once, when the player leaves the guild or the link ends.
    fn join_roles_to_take(&self, link: &Link) -> bool {
        (self.settings.join_roles().iter()).any(|&role| {
            self.join_role_ends(link.uuid, role)
                && self.may_have_join_role(link, role)
                && !self.role_records.leaves(link.discord, role)
        })
    }

    // The player is not in the guild, so the join roles become leaving roles of the member. Each
    // one then ends by its own answer, so one that stays takes no other one again.
    pub(in crate::bridge) fn join_roles_end(&mut self, link: &Link) {
        self.forget_ended_join_roles(link.uuid);
        if !self.join_roles_to_take(link) {
            return;
        }
        let reach = self.bot_reach();
        let leaving: Vec<NonZeroU64> = (self.settings.join_roles().iter().copied())
            .filter(|&role| self.join_role_ends(link.uuid, role) && !reach.deleted(role))
            .collect();
        (self.role_records).keep_member_roles(link.discord, &leaving, None);
    }

    // The verified role stays with a link outside the guild, so there it is no join role that
    // the member still has to lose.
    fn join_role_ends(&self, uuid: PlayerUuid, role: NonZeroU64) -> bool {
        self.settings.verified_role() != Some(role)
            || self.sure_membership(uuid) != Membership::Outside
    }

    // Whether the player has the join role from the bridge once Discord answered the syncs that
    // are on their way.
    fn has_join_role(&self, link: &Link, role: NonZeroU64) -> bool {
        let on_its_way = || self.role_records.giving.contains(&(link.discord, role));
        match self.role_queue.pending(link.discord, role) {
            Some(Pending::Take) => false,
            Some(Pending::Give) if on_its_way() => true,
            _ => self.role_records.given.contains(&(link.uuid, role)),
        }
    }

    // A removal on its way can still fail, so the player may keep its role.
    fn may_have_join_role(&self, link: &Link, role: NonZeroU64) -> bool {
        self.role_records.given.contains(&(link.uuid, role)) || self.has_join_role(link, role)
    }

    // No sync takes a role that is no join role anymore, that was deleted, or that is the verified
    // role too, so no answer would end its record.
    fn forget_ended_join_roles(&mut self, uuid: PlayerUuid) {
        let mut given = std::mem::take(&mut self.role_records.given);
        let reach = self.bot_reach();
        given.retain(|(owner, role)| {
            *owner != uuid
                || (self.settings.join_roles().contains(role)
                    && self.join_role_ends(uuid, *role)
                    && !reach.deleted(*role))
        });
        self.role_records.given = given;
    }

    pub(in crate::bridge) fn join_roles_on_their_way(&mut self, link: &Link, add: &[NonZeroU64]) {
        (self.role_records.giving)
            .retain(|(member, role)| *member != link.discord || !add.contains(role));
        for &role in add {
            if self.gives_as_join_role(link, role) {
                self.role_records.giving.push((link.discord, role));
            }
        }
    }

    pub(super) fn save_given_join_roles(&mut self) -> Option<Action> {
        let records = &mut self.role_records;
        if records.given == records.saved_given {
            return None;
        }
        records.saved_given = records.given.clone();
        Some(Action::Save(Part::GivenJoinRoles(records.given.clone())))
    }

    // Discord takes all roles from a member who leaves the server, so one who came back has none.
    // A sync on its way can still find them off the server, so its join roles go again too.
    pub(in crate::bridge) fn join_roles_go_again(&mut self, link: &Link) -> Option<Action> {
        self.role_records.forget_join_roles(link.uuid);
        (self.role_records.giving).retain(|(member, _)| *member != link.discord);
        self.save_given_join_roles()
    }

    // The roles that leave the member of a link that ended, and the saves. The dropped roles of a
    // sync run go too, because the run skips the member now. The UUID's join roles go too, so a
    // replaced link ends before the new link syncs, which then gets them.
    pub(in crate::bridge) fn link_ended(&mut self, link: &Link) -> (Vec<NonZeroU64>, Vec<Action>) {
        let mut remove: Vec<NonZeroU64> = self.settings.managed_roles().collect();
        if self.join_roles_to_take(link) {
            remove.extend(self.settings.join_roles());
        }
        remove.extend(self.role_records.dropped());
        self.role_records.forget_join_roles(link.uuid);
        for role in self.removals_with_sync(link.discord) {
            if !remove.contains(&role) {
                remove.push(role);
            }
        }
        let saves = self.roles_leave_ended_link(link, &remove);
        (remove, saves)
    }

    // The member of `old` is now linked to another player, and the sync of that link takes the
    // other synced roles. A role that the new link gives stays a leaving role until
    // Discord confirms that its sync gave it.
    pub(in crate::bridge) fn join_roles_leave(&mut self, old: &Link) -> Vec<Action> {
        let leaving: Vec<NonZeroU64> = (self.settings.join_roles().iter().copied())
            .filter(|&role| self.may_have_join_role(old, role))
            .collect();
        self.role_records.forget_join_roles(old.uuid);
        self.roles_leave_ended_link(old, &leaving)
    }

    // The leaving roles are saved before the given join roles, so a crash in between loses none.
    fn roles_leave_ended_link(&mut self, link: &Link, leaving: &[NonZeroU64]) -> Vec<Action> {
        (self.role_records).keep_member_roles(link.discord, leaving, Some(link.uuid));
        let removals = self.save_changed_removals();
        (removals.into_iter())
            .chain(self.save_given_join_roles())
            .collect()
    }
}

impl RoleRecords {
    pub(super) fn forget_join_roles(&mut self, uuid: PlayerUuid) {
        self.given.retain(|(owner, _)| *owner != uuid);
    }
}
