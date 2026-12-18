use std::time::Instant;

use super::member_list::ListAnnouncement;
use super::panel_pages::Area;
use super::{Action, Core, PlayerUuid};

impl Core {
    // Each feature that reads the member list hears of a change here.
    pub(super) fn list_announced(
        &mut self,
        announcement: ListAnnouncement,
        now: Instant,
    ) -> Vec<Action> {
        let mut actions = self.rank_changed(&announcement, now);
        actions.extend(self.announced(announcement, now));
        actions
    }

    fn announced(&mut self, announcement: ListAnnouncement, now: Instant) -> Vec<Action> {
        match announcement {
            ListAnnouncement::Listed { online, guild, .. } => {
                if let Some(guild) = guild {
                    self.bridge_account.found_guild(guild);
                }
                let mut actions = self.sync_all_links();
                actions.extend(self.show_ranks());
                // The setup checklist names the guild and the bridge account's rank.
                actions.extend(self.redraw_panels(|area| area == Area::Overview));
                actions.extend(self.seen_in_list(online, now));
                actions.extend(self.last_seen_listed());
                actions.extend(self.guild_data_listed());
                let mut players: Vec<(String, PlayerUuid)> = self
                    .listed_members()
                    .into_iter()
                    .filter_map(|member| {
                        let name = member.name.to_ascii_lowercase();
                        Some((name, member.uuid?))
                    })
                    .collect();
                players.sort();
                let players = players.into_iter().map(|(_, uuid)| uuid).collect();
                actions.extend(self.auto_link_queue(players, now));
                actions.extend(self.ranks_listed(now));
                actions
            }
            ListAnnouncement::Failed => {
                let mut actions = self.guild_data_listed();
                actions.extend(self.ranks_not_listed());
                actions
            }
            ListAnnouncement::Joined(uuid) => self.auto_link_queue(vec![uuid], now),
            ListAnnouncement::Named(uuid) => {
                let mut actions = self.sync_link_of(uuid);
                actions.extend(self.auto_link_queue(vec![uuid], now));
                actions
            }
            ListAnnouncement::Changed(uuid) => self.sync_link_of(uuid),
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
