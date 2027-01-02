use std::time::Instant;

use super::member_list::ListAnnouncement;
use super::{Action, Core, PlayerUuid};

impl Core {
    // Each feature that reads the member list hears of a change here.
    pub(super) fn list_announced(
        &mut self,
        announcement: ListAnnouncement,
        now: Instant,
    ) -> Vec<Action> {
        let mut actions = self.rank_changed(&announcement, now);
        // One save for the names whose lookups end one after the other, and one for a join.
        let more = match announcement {
            ListAnnouncement::Named(_) => self.member_list_finding(),
            ListAnnouncement::Joined => true,
            _ => false,
        };
        actions.extend(self.announced(announcement, now));
        if !more {
            actions.extend(self.save_kept_guild());
        }
        actions
    }

    fn announced(&mut self, announcement: ListAnnouncement, now: Instant) -> Vec<Action> {
        match announcement {
            ListAnnouncement::Listed {
                online,
                others_stayed,
                before_leave,
                ..
            } => {
                let mut actions = self.sync_all_links();
                self.first_listed_due();
                if !before_leave {
                    // Before the lookups of the online names, which count the missed logins.
                    self.logins_listed(&online, now);
                }
                actions.extend(self.seen_in_list(online, now));
                self.guild_data_listed();
                if !before_leave {
                    self.end_gap(now);
                    self.join_links.list_came();
                    actions.extend(self.guild_master_listed(others_stayed));
                }
                let mut players: Vec<(String, PlayerUuid)> = self
                    .listed_members()
                    .into_iter()
                    .filter_map(|member| {
                        let name = member.name.plain().to_ascii_lowercase();
                        Some((name, member.uuid?))
                    })
                    .collect();
                players.sort();
                let players: Vec<PlayerUuid> = players.into_iter().map(|(_, uuid)| uuid).collect();
                actions.extend(self.joined_in_list(&players, now));
                actions.extend(self.link_members_listed(now));
                actions.extend(self.ranks_listed(now));
                actions.extend(self.bans_outside());
                actions.extend(self.join_dates_outside());
                actions.extend(self.join_names_outside());
                actions.extend(self.rank_records_listed(now));
                actions.extend(self.gains_outside(now));
                self.slots_after_list(now);
                actions
            }
            ListAnnouncement::Failed => {
                self.guild_data_listed();
                // A cut list can show that the guild is the kept one.
                self.slots_after_list(now);
                self.ranks_not_listed()
            }
            // /link can have read the new member's profile before.
            ListAnnouncement::Joined => self.next_member_search(now),
            ListAnnouncement::Named(uuid) => {
                let mut actions = self.first_listed_named(uuid, now);
                actions.extend(self.banned_listed(&[uuid], now));
                actions.extend(self.joins_missed(&[uuid], now));
                actions.extend(self.joined_in_list(&[uuid], now));
                actions.extend(self.sync_link_of(uuid));
                actions.extend(self.next_member_search(now));
                actions
            }
            ListAnnouncement::Changed(uuid) => {
                let mut actions = self.sync_link_of(uuid);
                actions.extend(self.bans_outside());
                actions.extend(self.join_dates_outside());
                actions.extend(self.join_names_outside());
                actions
            }
            ListAnnouncement::Settled => {
                self.slots_after_list(now);
                let mut actions = self.sync_unlisted_links();
                actions.extend(self.settle_last_seen());
                actions.extend(self.set_first_listed(now));
                actions.extend(self.rank_records_listed(now));
                actions.extend(self.gains_outside(now));
                actions.extend(self.bans_outside());
                actions.extend(self.join_dates_outside());
                actions.extend(self.join_names_outside());
                actions
            }
        }
    }
}
