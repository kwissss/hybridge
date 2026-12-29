// An old name is a listed name that no player has, so a member had it before a rename. The list does
// not show which member. The guild data has the UUID of every member, so it shows who left, but it
// gives no role, no rank, and no place in the list.
use std::time::Instant;

use super::{ListAnnouncement, MemberList, Membership};
use crate::bridge::disabled::Feature;
use crate::bridge::discord_text::OutsideText;
use crate::bridge::hypixel_answers::Asked;
use crate::bridge::lookups::GUILD_TTL;
use crate::bridge::{Action, Cause, Core, PlayerUuid};

impl MemberList {
    fn has_old_names(&self) -> bool {
        self.known && !self.has_unknown() && !self.pending.is_empty()
    }
}

impl Core {
    // Hypixel's API policy allows a read of the guild that nobody asked for only to sync the Discord
    // roles. Without the pause after a failed read, each list would send the request again.
    pub(super) fn ask_about_old_names(&mut self, now: Instant) -> Vec<Action> {
        if !self.settings.syncs_roles() || !self.can_run(Feature::RoleSync) {
            return vec![];
        }
        if !self.member_list.has_old_names() || self.guild_data.failed_within(GUILD_TTL, now) {
            return vec![];
        }
        self.ask_guild_data(Asked::InBackground, Cause::RoleSync, now)
    }

    pub(in crate::bridge) fn old_names_asked(&self) -> bool {
        self.member_list.has_old_names() && self.guild_data.asking()
    }

    // The list settled before the guild data came, so the members who left still have their roles.
    pub(in crate::bridge) fn old_names_read(&mut self, now: Instant) -> Vec<Action> {
        if !self.member_list.has_old_names() {
            return vec![];
        }
        self.last_seen.check_again();
        self.list_announced(ListAnnouncement::Settled, now)
    }

    // For a reader that takes something away for good, such as a role. It gives Unknown in place of
    // Outside for a player whose old name the list can still show. Other readers ask `membership`,
    // because with Unknown there, an officer could not ban a renamed member, and one such player
    // would stop the whole waitlist.
    pub(in crate::bridge) fn sure_membership(&self, uuid: PlayerUuid) -> Membership {
        let membership = self.membership(uuid);
        let list = &self.member_list;
        if membership != Membership::Outside || list.left.contains(&uuid) {
            return membership;
        }
        let maybe_listed = if list.has_unknown() {
            // `membership` gives Outside for a player who logged in under a new name since the list.
            self.guild_data.member(uuid).is_some()
        } else {
            list.has_old_names() && self.settings.lookups() && !self.guild_data_lacks(uuid)
        };
        if maybe_listed {
            Membership::Unknown
        } else {
            Membership::Outside
        }
    }

    // For the join date, which no later list brings back. Without a key, `sure_membership` gives
    // Outside for a member whom the list shows by an old name. Guild data newer than the list can
    // name a member whose rejoin the bridge missed.
    pub(in crate::bridge) fn surely_left(&self, uuid: PlayerUuid) -> bool {
        let list = &self.member_list;
        let newer = (self.guild_data.last())
            .is_some_and(|read| list.read_at.is_none_or(|listed| read.at >= listed));
        !self.may_be_member(uuid)
            && (list.left.contains(&uuid) || !list.has_old_names() || self.settings.lookups())
            && !(newer && self.guild_data.member(uuid).is_some())
    }

    // For the choice of the Hypixel key, and before a join date goes. `membership` gives Outside for a player whom the directory
    // named since the list, also while the list shows a name that can be their old one.
    pub(in crate::bridge) fn may_be_member(&self, uuid: PlayerUuid) -> bool {
        self.sure_membership(uuid) != Membership::Outside
            || self.member_list.membership(uuid) == Membership::Unknown
    }

    // Guild data from long before the list can lack a member who joined since, and the guild data
    // of another guild lacks every member of this one.
    fn guild_data_lacks(&self, uuid: PlayerUuid) -> bool {
        let Some(read) = self.guild_data.last() else {
            return false;
        };
        let Some(guild) = &read.guild else {
            return false;
        };
        let recent = (self.member_list.read_at).is_some_and(|listed| listed <= read.at + GUILD_TTL);
        let shown = self.shown_guild.name() == Some(&OutsideText::from(&guild.name));
        recent && shown && !guild.members.contains_key(&uuid)
    }
}
