use std::time::Instant;

use super::accounts::LinkFinding;
use super::directory::{Announcement, Player};
use super::joining::JoinFinding;
use super::{Action, Core};

impl Core {
    // A UUID now has a name.
    pub(super) fn name_announced(&mut self, player: &Player, now: Instant) -> Vec<Action> {
        self.member_list_named(player, now)
    }

    // Each feature takes the entries that waited for the name from its own state.
    pub(super) fn announce(&mut self, announcement: &Announcement, now: Instant) -> Vec<Action> {
        let mut actions = self.member_list_found(announcement, now);
        // Mojang cannot always name a player, and last seen times do without them.
        for ((at, online), found) in self.last_seen.finding.collect(announcement) {
            if let Ok(player) = found {
                actions.extend(self.seen_found(player.uuid, at, online));
            }
        }
        for (line, found) in self.notifications.finding.collect(announcement) {
            actions.extend(self.notification_found(line, found, now));
        }
        // A kicker without a UUID leaves the kick without a kicker.
        for ((uuid, at), found) in self.departures.finding.collect(announcement) {
            if let Ok(kicker) = found {
                actions.extend(self.kicker_found(uuid, at, kicker.uuid));
            }
        }
        for (line, found) in self.chat_authors.finding.collect(announcement) {
            actions.extend(self.author_found(line, found, now));
        }
        for ((officer, interaction), found) in self.bans.finding.collect(announcement) {
            actions.extend(self.unban_found(officer, interaction.token, found));
        }
        for ((action, reply), found) in self.moderation.finding.collect(announcement) {
            actions.extend(self.officer_player_found(*action, reply, found, now));
        }
        for (JoinFinding::Request, found) in self.joining.finding.collect(announcement) {
            actions.extend(self.join_request_checked(found, now));
        }
        for (finding, found) in self.links.finding.collect(announcement) {
            actions.extend(match finding {
                LinkFinding::Force {
                    admin,
                    member,
                    token,
                } => self.force_link_found(admin, member, token, found),
                LinkFinding::Unlink(requester) => self.unlink_found(requester, found, now),
                LinkFinding::Profile(link) => self.profile_link_found(link, found, now),
            });
        }
        for (entry, found) in self.lookup_commands.finding.collect(announcement) {
            actions.extend(self.lookup_found(entry, found, now));
        }
        actions
    }
}
