use std::num::NonZeroU64;

use super::member_list::Membership;
use super::role_queue::Pending;
use super::{Action, Core, Link, Part, PlayerUuid};

// Which join roles a sync gives, which ones count as given, and when they leave.
impl Core {
    // `again` holds given join roles that go once more, by member and role.
    pub(super) fn new_join_roles(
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
    pub(super) fn gives_as_join_role(&self, link: &Link, role: NonZeroU64) -> bool {
        self.settings.join_roles().contains(&role) && self.membership(link.uuid) == Membership::In
    }

    // Whether the member has a join role from the bridge that is not leaving yet. Then all the
    // join roles leave, once, when the player leaves the guild or the link ends.
    pub(super) fn join_roles_to_take(&self, link: &Link) -> bool {
        (self.settings.join_roles().iter()).any(|&role| {
            self.join_role_ends(link.uuid, role)
                && self.may_have_join_role(link, role)
                && !self.waiting_removals.leaves(link.discord, role)
        })
    }

    // The player is not in the guild, so the join roles become leaving roles of the member. Each
    // one then ends by its own answer, so one that stays takes no other one again.
    pub(super) fn join_roles_end(&mut self, link: &Link) {
        self.forget_ended_join_roles(link.uuid);
        if !self.join_roles_to_take(link) {
            return;
        }
        let reach = self.bot_reach();
        let leaving: Vec<NonZeroU64> = (self.settings.join_roles().iter().copied())
            .filter(|&role| self.join_role_ends(link.uuid, role) && !reach.deleted(role))
            .collect();
        (self.waiting_removals).keep_member_roles(link.discord, &leaving, None);
    }

    // The verified role stays with a link outside the guild, so there it is no join role that
    // the member still has to lose.
    fn join_role_ends(&self, uuid: PlayerUuid, role: NonZeroU64) -> bool {
        self.settings.verified_role() != Some(role) || self.membership(uuid) != Membership::Outside
    }

    // Whether the player has the join role from the bridge once Discord answered the syncs that
    // are on their way.
    fn has_join_role(&self, link: &Link, role: NonZeroU64) -> bool {
        let on_its_way = || self.role_sync.giving.contains(&(link.discord, role));
        match self.role_queue.pending(link.discord, role) {
            Some(Pending::Take) => false,
            Some(Pending::Give) if on_its_way() => true,
            _ => self.role_sync.given.contains(&(link.uuid, role)),
        }
    }

    // A removal on its way can still fail, so the player may keep its role.
    fn may_have_join_role(&self, link: &Link, role: NonZeroU64) -> bool {
        self.role_sync.given.contains(&(link.uuid, role)) || self.has_join_role(link, role)
    }

    // No sync takes a role that is no join role anymore, that was deleted, or that is the verified
    // role too, so no answer would end its record.
    fn forget_ended_join_roles(&mut self, uuid: PlayerUuid) {
        let mut given = std::mem::take(&mut self.role_sync.given);
        let reach = self.bot_reach();
        given.retain(|(owner, role)| {
            *owner != uuid
                || (self.settings.join_roles().contains(role)
                    && self.join_role_ends(uuid, *role)
                    && !reach.deleted(*role))
        });
        self.role_sync.given = given;
    }

    // Whether the bridge had given the player join roles.
    pub(super) fn forget_join_roles(&mut self, uuid: PlayerUuid) -> bool {
        let before = self.role_sync.given.len();
        self.role_sync.given.retain(|(owner, _)| *owner != uuid);
        self.role_sync.given.len() != before
    }

    pub(super) fn save_given_join_roles(&self) -> Action {
        Action::Save(Part::GivenJoinRoles(self.role_sync.given.clone()))
    }

    // The member of `old` is now linked to another player, and the sync of that link takes the
    // other synced roles. A role that the new link gives stays a leaving role until
    // Discord confirms that its sync gave it.
    pub(super) fn join_roles_leave(&mut self, old: &Link) -> Vec<Action> {
        let leaving: Vec<NonZeroU64> = (self.settings.join_roles().iter().copied())
            .filter(|&role| self.may_have_join_role(old, role))
            .collect();
        let mut actions = Vec::new();
        (self.waiting_removals).keep_member_roles(old.discord, &leaving, Some(old.uuid));
        if self.waiting_removals.unsaved() {
            actions.push(self.save_waiting_removals());
        }
        if self.forget_join_roles(old.uuid) {
            actions.push(self.save_given_join_roles());
        }
        actions
    }
}
