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
        actions.extend(self.inviter_found(&announcement));
        // A request still waits for the lookup of its name. The join of its player can wait for the
        // same lookup, and must be on record before the request goes on.
        let card = |finding: &JoinFinding| matches!(finding, JoinFinding::Card(..));
        for (finding, found) in self.joining.finding.collect_if(&announcement, card) {
            if let JoinFinding::Card(tag, requested) = finding {
                actions.extend(self.join_card_found(tag, requested, found));
            }
        }
        actions
    }

    // Each feature takes the entries that waited for the name from its own state.
    pub(super) fn announce(&mut self, announcement: &Announcement, now: Instant) -> Vec<Action> {
        let mut actions = self.member_list_found(announcement, now);
        actions.extend(self.seen_found(announcement, now));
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
        actions.extend(self.announce_to_officers(announcement, now));
        for (finding, found) in self.joining.finding.collect(announcement) {
            actions.extend(match finding {
                JoinFinding::Request(player, at) => {
                    self.join_request_checked(player, found, at, now)
                }
                JoinFinding::Card(tag, requested) => self.join_card_found(tag, requested, found),
            });
        }
        actions.extend(self.inviter_found(announcement));
        actions.extend(self.announce_to_members(announcement, now));
        actions
    }

    // `name_limited` answers each entry here. One that it misses gets no answer, or keeps
    // `answer_during_limits` running without end.
    pub(super) fn a_person_waits_for(&self, name: &str) -> bool {
        self.bans.finding.has(name, |_| true)
            || self.moderation.finding.has(name, |_| true)
            || self.links.finding.has(name, |_| true)
            || self.inactivity_notices.finding.has(name, |_| true)
            || self.player_commands.finding.has(name, |_| true)
            || (self.chat_authors.finding).has(name, |line| line.command.is_some())
            || self.checks_name(name)
    }

    pub(super) fn a_line_waits_for(&self, name: &str) -> bool {
        self.chat_authors.finding.has(name, |_| true)
            || self.notifications.finding.has(name, |_| true)
            || self.joining.finding.has(name, |_| true)
            || self.invitation_cards.finding.has(name, |_| true)
    }

    // Only the people who wait hear of the answer. The line of a command stays for its author.
    pub(super) fn announce_to_people(
        &mut self,
        announcement: &Announcement,
        now: Instant,
    ) -> Vec<Action> {
        let commands: Vec<_> = (self.chat_authors.finding.named(&announcement.name))
            .filter_map(|line| Some((line.chat, line.command.take()?)))
            .collect();
        let mut actions = Vec::new();
        for (chat, command) in commands {
            let found = announcement.answer_for(announcement.name.clone());
            actions.extend(self.author_command_found(chat, command, found, now));
        }
        actions.extend(self.announce_to_officers(announcement, now));
        actions.extend(self.announce_to_members(announcement, now));
        actions
    }

    fn announce_to_officers(&mut self, announcement: &Announcement, now: Instant) -> Vec<Action> {
        let mut actions = Vec::new();
        for ((officer, requester), found) in self.bans.finding.collect(announcement) {
            let found = found.map_err(|unknown| unknown.text().to_string().into());
            actions.extend(self.unban_found(officer, requester, found));
        }
        for ((action, reply), found) in self.moderation.finding.collect(announcement) {
            actions.extend(self.officer_player_found(*action, reply, found, now));
        }
        actions
    }

    fn announce_to_members(&mut self, announcement: &Announcement, now: Instant) -> Vec<Action> {
        let mut actions = Vec::new();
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
        // After the links, so a /forcelink that waits for the same player counts.
        for (notice, found) in self.inactivity_notices.finding.collect(announcement) {
            actions.extend(self.notice_player_found(notice, found, now));
        }
        for (pending, found) in self.player_commands.finding.collect(announcement) {
            actions.extend(self.command_player_found(pending, found, now));
        }
        actions
    }
}
