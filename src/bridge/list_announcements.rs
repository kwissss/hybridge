use std::time::Instant;

use super::member_list::ListAnnouncement;
use super::panel_pages::Area;
use super::{Action, Core};

impl Core {
    // Each feature that reads the member list hears of a change here.
    pub(super) fn list_announced(
        &mut self,
        announcement: ListAnnouncement,
        now: Instant,
    ) -> Vec<Action> {
        match announcement {
            ListAnnouncement::Listed { online, guild } => {
                if let Some(guild) = guild {
                    self.bridge_account.found_guild(guild);
                }
                let mut actions = self.sync_all_links();
                actions.extend(self.show_ranks());
                actions.extend(self.seen_in_list(online, now));
                actions.extend(self.last_seen_listed());
                actions.extend(self.members_listed());
                let mut players: Vec<(Option<String>, String)> = self
                    .listed_members()
                    .into_iter()
                    .map(|member| (member.uuid.map(String::from), member.name.to_string()))
                    .collect();
                players.sort_by_key(|(_, name)| name.to_ascii_lowercase());
                actions.extend(self.auto_link_queue(players, now));
                actions.extend(self.ranks_listed(now));
                actions
            }
            ListAnnouncement::Failed => {
                let mut actions = self.members_listed();
                actions.extend(self.ranks_not_listed());
                actions
            }
            ListAnnouncement::Joined(player) => {
                let uuid = self.uuid_of(&player).map(String::from);
                self.auto_link_queue(vec![(uuid, player)], now)
            }
            ListAnnouncement::Changed(uuid) => self.sync_link_of(&uuid),
            ListAnnouncement::Settled => {
                let mut actions = self.settle_last_seen();
                let areas = match actions.is_empty() {
                    true => &[Area::AutoRanks][..],
                    false => &[Area::AutoRanks, Area::Members][..],
                };
                actions.extend(self.redraw_panels(|area| areas.contains(&area)));
                actions
            }
        }
    }
}
