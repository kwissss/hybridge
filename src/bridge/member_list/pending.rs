use std::time::Instant;

use super::ListAnnouncement;
use crate::bridge::directory::{Announcement, Missing, Player};
use crate::bridge::{Action, Core};

impl Core {
    // A pending name moves to its UUID, whichever feature asked the player directory.
    pub(in crate::bridge) fn member_list_found(
        &mut self,
        announcement: &Announcement,
        now: Instant,
    ) -> Vec<Action> {
        let answered = !self.member_list.finding.collect(announcement).is_empty();
        let mut actions = Vec::new();
        match &announcement.answer {
            Ok(player) => actions.extend(self.member_list_named(player, now)),
            Err(Missing::Unavailable) if answered => {
                self.member_list.failed.insert(announcement.name.clone());
            }
            Err(_) => {}
        }
        if answered && self.member_list.finding.is_empty() {
            actions.extend(self.ask_about_old_names(now));
            actions.extend(self.list_announced(ListAnnouncement::Settled, now));
        }
        actions.extend(self.held_list_found(announcement, now));
        actions
    }

    // The player directory now gives a pending name its UUID.
    pub(in crate::bridge) fn member_list_named(
        &mut self,
        player: &Player,
        now: Instant,
    ) -> Vec<Action> {
        let key = player.name.plain().to_ascii_lowercase();
        self.member_list.failed.remove(&key);
        if self.member_list.new_members.named(&key, player.uuid) {
            self.lookups.outside_refusals.forget(player.uuid);
        }
        let Some((_, rank)) = self.member_list.pending.remove(&key) else {
            return vec![];
        };
        let uuid = player.uuid;
        self.member_list.members.insert(uuid, rank);
        self.list_announced(ListAnnouncement::Named(uuid), now)
    }

    // Lookups of pending names that have not answered yet.
    pub(in crate::bridge) fn member_list_finding(&self) -> bool {
        !self.member_list.finding.is_empty()
    }

    pub(in crate::bridge) fn member_list_pending(&self, name: &str) -> bool {
        (self.member_list.pending).contains_key(&name.to_ascii_lowercase())
    }

    // Mojang gave the listed name to no player, so a member had it before a rename.
    pub(in crate::bridge) fn member_list_has_old_name(&self, name: &str) -> bool {
        let list = &self.member_list;
        let failed = list.failed.contains(&name.to_ascii_lowercase());
        self.member_list_pending(name) && !failed && !list.finding.has(name, |()| true)
    }
}
