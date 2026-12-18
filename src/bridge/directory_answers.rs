use std::time::Instant;

use super::accounts::LinkFinding;
use super::bans::BanFinding;
use super::directory::{Announcement, Missing};
use super::joining::JoinFinding;
use super::panel_pages::Area;
use super::{Action, Core};

impl Core {
    // A UUID now has a name, which the pages that name members show.
    pub(super) fn name_announced(&mut self) -> Vec<Action> {
        self.redraw_panels(|area| matches!(area, Area::Members | Area::Purge))
    }

    // Each feature takes the entries that waited for the name from its own state.
    pub(super) fn announce(&mut self, announcement: &Announcement, now: Instant) -> Vec<Action> {
        let name = &announcement.name;
        let mut actions = Vec::new();
        // Rows from before they held the UUID wait under their name.
        if self
            .old_rows
            .iter()
            .any(|row| announcement.names(&row.name))
        {
            let (player, uuid) = announcement.answer_for(name.clone());
            actions.extend(self.stored_found(&player, uuid, now));
        }
        let (player, uuid) = announcement.answer_for(name.clone());
        let uuid = texted(&player, uuid);
        actions.extend(self.listed_found(player, uuid));
        // Mojang cannot always name a player, and last seen times and join dates do without them.
        for ((at, online), player, uuid) in self.last_seen.finding.collect(announcement) {
            if let Ok(uuid) = uuid {
                actions.extend(self.seen_found(player, uuid, at, online));
            }
        }
        for ((at, kick), player, uuid) in self.departing.collect(announcement) {
            if let Ok(uuid) = uuid {
                actions.extend(self.left_found(uuid.clone()));
                actions.extend(self.departed(uuid, player, at, kick));
            }
        }
        for ((), player, uuid) in self.roster.finding.collect(announcement) {
            actions.extend(self.rostered_found(texted(&player, uuid)));
        }
        for (until, player, uuid) in self.mutes.finding.collect(announcement) {
            actions.extend(self.mute_found(texted(&player, uuid), until, now));
        }
        for (finding, player, uuid) in self.bans.finding.collect(announcement) {
            let uuid = texted(&player, uuid);
            actions.extend(match finding {
                BanFinding::Ban(action, interaction) => {
                    self.ban_found(*action, interaction, &player, uuid, now)
                }
                BanFinding::Unban {
                    officer,
                    interaction,
                } => self.unban_found(officer, interaction.token, &player, uuid),
            });
        }
        for (finding, player, uuid) in self.joining.finding.collect(announcement) {
            let uuid = texted(&player, uuid);
            actions.extend(match (finding, uuid) {
                (JoinFinding::Request, uuid) => self.join_request_checked(&player, uuid, now),
                (JoinFinding::Joined(at), uuid) => self.join_checked(&player, uuid, at, now),
                (JoinFinding::JoinDate(at), Ok(uuid)) => self.joined_by_uuid(&uuid, at, now),
                (JoinFinding::JoinDate(_), Err(_)) => vec![],
            });
        }
        for (finding, player, uuid) in self.links.finding.collect(announcement) {
            let uuid = texted(&player, uuid);
            actions.extend(match finding {
                LinkFinding::Code {
                    member,
                    token,
                    chat,
                } => self.link_code_found(member, token, chat, &player, uuid, now),
                LinkFinding::Force {
                    admin,
                    member,
                    token,
                } => self.force_link_found(admin, member, token, &player, uuid),
                LinkFinding::Unlink(requester) => self.unlink_found(requester, &player, uuid, now),
            });
        }
        for (waiter, player, uuid) in self.lookups.finding.collect(announcement) {
            let uuid = texted(&player, uuid);
            let outcomes = self.lookups.uuid_found(waiter, player, uuid, now);
            actions.extend(self.lookup_outcomes(outcomes, now));
        }
        actions
    }
}

fn texted(player: &str, uuid: Result<String, Missing>) -> Result<String, String> {
    uuid.map_err(|missing| missing.text(player))
}
