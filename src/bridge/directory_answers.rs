use std::time::Instant;

use super::accounts::LinkFinding;
use super::directory::{Announcement, Player};
use super::joining::JoinFinding;
use super::{Action, Core};

impl Core {
    // A UUID now has a name.
    pub(super) fn name_announced(&mut self, player: &Player, now: Instant) -> Vec<Action> {
        let mut actions = self.member_list_named(player, now);
        let announcement = Announcement {
            name: player.name.plain().to_ascii_lowercase(),
            answer: Ok(player.clone()),
        };
        for (finding, found) in self.joining.finding.collect(&announcement) {
            match finding {
                JoinFinding::Card(tag, requested) => {
                    actions.extend(self.join_card_found(tag, requested, found));
                }
                // The join of its player can wait for the same lookup of the name, and must be on
                // record before the request goes on.
                JoinFinding::Request(_) => self.joining.finding.push(&announcement.name, finding),
            }
        }
        actions
    }

    // Each feature takes the entries that waited for the name from its own state.
    pub(super) fn announce(&mut self, announcement: &Announcement, now: Instant) -> Vec<Action> {
        let mut actions = self.member_list_found(announcement, now);
        actions.extend(self.seen_found(announcement));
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
        for ((officer, requester), found) in self.bans.finding.collect(announcement) {
            actions.extend(self.unban_found(officer, requester, found));
        }
        for ((action, reply), found) in self.moderation.finding.collect(announcement) {
            actions.extend(self.officer_player_found(*action, reply, found, now));
        }
        for (finding, found) in self.joining.finding.collect(announcement) {
            actions.extend(match finding {
                JoinFinding::Request(at) => self.join_request_checked(found, at, now),
                JoinFinding::Card(tag, requested) => self.join_card_found(tag, requested, found),
            });
        }
        for (finding, found) in self.links.finding.collect(announcement) {
            actions.extend(match finding {
                LinkFinding::Force {
                    admin,
                    member,
                    requester,
                } => self.force_link_found(admin, member, requester, found),
                LinkFinding::Unlink(requester) => self.unlink_found(requester, found),
                LinkFinding::Profile(link) => self.profile_link_found(link, found, now),
            });
        }
        for (pending, found) in self.player_commands.finding.collect(announcement) {
            actions.extend(self.command_player_found(pending, found, now));
        }
        for ((fetch, _), found) in self.soopy.finding.collect(announcement) {
            actions.extend(self.soopy_player_found(fetch, found, now));
        }
        actions
    }
}
