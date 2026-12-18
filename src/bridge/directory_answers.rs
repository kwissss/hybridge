use std::time::Instant;

use super::accounts::LinkFinding;
use super::bans::BanFinding;
use super::directory::Announcement;
use super::joining::JoinFinding;
use super::panel_pages::Area;
use super::{Action, Core};

impl Core {
    // A UUID now has a name, which the pages that name members show.
    pub(super) fn name_announced(&mut self) -> Vec<Action> {
        self.redraw_panels(|area| matches!(area, Area::Members | Area::Purge | Area::Bans))
    }

    // Each feature takes the entries that waited for the name from its own state.
    pub(super) fn announce(&mut self, announcement: &Announcement, now: Instant) -> Vec<Action> {
        let name = &announcement.name;
        let mut actions = self.listed_found(announcement.answer_for(name.clone()));
        // Mojang cannot always name a player, and last seen times and join dates do without them.
        for ((at, online), found) in self.last_seen.finding.collect(announcement) {
            if let Ok(player) = found {
                actions.extend(self.seen_found(player.uuid, at, online));
            }
        }
        for ((at, kick, kicker), found) in self.departing.collect(announcement) {
            if let Ok(player) = found {
                actions.extend(self.left_found(player.uuid.clone()));
                actions.extend(self.departed(player.uuid, at, kick, kicker, now));
            }
        }
        // A kicker without a UUID leaves the kick without a kicker.
        for ((uuid, at), found) in self.kicking.collect(announcement) {
            if let Ok(kicker) = found {
                actions.extend(self.kicker_found(&uuid, at, kicker.uuid));
            }
        }
        for (message, found) in self.chat_posts.finding.collect(announcement) {
            self.chat_player_found(message, found);
        }
        for (number, _) in self.head_emojis.finding.collect(announcement) {
            self.head_player_found(number);
        }
        for ((tag, at), found) in self.login_notices.finding.collect(announcement) {
            actions.extend(self.login_notice_found(tag, at, found));
        }
        if !self.auto_ranks.finding.collect(announcement).is_empty() {
            actions.extend(self.redraw_panels(|area| area == Area::AutoRanks));
        }
        for ((), found) in self.roster.finding.collect(announcement) {
            actions.extend(self.rostered_found(found.ok()));
        }
        for (until, found) in self.mutes.finding.collect(announcement) {
            actions.extend(self.mute_found(found.ok(), until, now));
        }
        for (finding, found) in self.bans.finding.collect(announcement) {
            actions.extend(match finding {
                BanFinding::Ban(action, interaction) => {
                    self.ban_found(*action, interaction, found, now)
                }
                BanFinding::Unban {
                    officer,
                    interaction,
                } => self.unban_found(officer, interaction.token, found),
            });
        }
        for ((action, reply), found) in self.invites.finding.collect(announcement) {
            actions.extend(self.invite_found(*action, reply, found, now));
        }
        for ((action, reply), found) in self.rank_waits.finding.collect(announcement) {
            actions.extend(self.rank_member_found(*action, reply, found, now));
        }
        for (finding, found) in self.joining.finding.collect(announcement) {
            actions.extend(match (finding, found) {
                (JoinFinding::Request, found) => self.join_request_checked(found, now),
                (JoinFinding::Joined(at), found) => self.join_checked(found, at, now),
                (JoinFinding::JoinDate(at), Ok(player)) => {
                    self.joined_by_uuid(&player.uuid, at, now)
                }
                (JoinFinding::JoinDate(_), Err(_)) => vec![],
            });
        }
        for (finding, found) in self.links.finding.collect(announcement) {
            actions.extend(match finding {
                LinkFinding::Code {
                    member,
                    token,
                    chat,
                } => self.link_code_found(member, token, chat, found, now),
                LinkFinding::Force {
                    admin,
                    member,
                    token,
                } => self.force_link_found(admin, member, token, found),
                LinkFinding::Unlink(requester) => self.unlink_found(requester, found, now),
            });
        }
        for (ask, found) in self.lookups.finding.collect(announcement) {
            let outcomes = self.lookups.uuid_found(ask, found, now);
            actions.extend(self.lookup_outcomes(outcomes, now));
        }
        actions
    }
}
