use std::collections::VecDeque;
use std::time::Instant;

use super::awaiting::{NO_ANSWER, Waiter};
use super::commands::guild::{self, ACCEPT};
use super::commands::level::SkyBlockLevel;
use super::commands::{replies, result_embed};
use super::embeds::{Embed, GREEN, RED, YELLOW};
use super::waitlist::waiting;
use super::{Action, Core};

// A join request that the bridge accepts without an officer, while it waits for Hypixel's reply.
struct Accept {
    player: String,
    // Why the bridge accepts, for the audit entry.
    reason: String,
}

#[derive(Default)]
pub struct Joining {
    accepts: VecDeque<Accept>,
}

fn accept_audit(accept: Accept, reply: &str, color: u32) -> Action {
    Action::audit(Embed {
        fields: vec![
            ("Player".into(), accept.player),
            ("Reason".into(), accept.reason),
            ("Reply".into(), reply.into()),
        ],
        ..result_embed("Auto-accept", "", color)
    })
}

impl Core {
    // The ban check came first, so the player is not banned.
    pub(super) fn join_unbanned(&mut self, player: &str, now: Instant) -> Vec<Action> {
        let queue = self.waitlist.queue().len();
        if self.waitlist_open() && queue > 0 {
            // Nobody skips the line by accident, so the officers see where the player stands.
            let note = match self.queue_place(player) {
                Some(place) => format!("{player} is number {place} on the waitlist."),
                None => format!("{player} is not on the waitlist, and {}", waiting(queue)),
            };
            return self.join_request(player, &note, true);
        }
        if !self.settings.auto_accept {
            return self.join_request(player, "", true);
        }
        if self.settings.min_level == 0 || self.links.of_player(player).is_none() {
            return self.auto_accept(player, None);
        }
        if !self.settings.lookups {
            return self.not_taken(
                player,
                "lookups are not configured, so Hybridge cannot check the SkyBlock level",
            );
        }
        let outcomes = self.lookups.level_for_auto_accept(player.into(), now);
        self.lookup_outcomes(outcomes, now)
    }

    pub(super) fn join_level_found(
        &mut self,
        player: &str,
        level: Result<SkyBlockLevel, String>,
    ) -> Vec<Action> {
        match level {
            Ok(level) => self.auto_accept(player, Some(level.experience / 100)),
            Err(text) => {
                let note = format!("Auto-accept could not check the SkyBlock level. {text}");
                self.join_request(player, &note, true)
            }
        }
    }

    // The level is None when no minimum applies.
    fn auto_accept(&mut self, player: &str, level: Option<u64>) -> Vec<Action> {
        let Some(member) = self.links.of_player(player).map(|link| link.discord) else {
            return self.not_taken(player, "they have no linked Discord account");
        };
        let min = self.settings.min_level;
        let reason = match level {
            Some(level) if level < u64::from(min) => {
                let why = format!("their SkyBlock level is {level}, below the minimum of {min}");
                return self.not_taken(player, &why);
            }
            Some(level) => format!(
                "Linked to <@{member}>, not banned, and SkyBlock level {level} of at least {min}."
            ),
            None => format!("Linked to <@{member}>, and not banned."),
        };
        let line = format!("g accept {player}");
        self.send_queue.push(line.clone());
        self.awaiting.push(Waiter::Joining, &line);
        self.joining.accepts.push_back(Accept {
            player: player.into(),
            reason,
        });
        vec![]
    }

    fn not_taken(&self, player: &str, why: &str) -> Vec<Action> {
        let note = format!("Auto-accept did not take this player, because {why}.");
        self.join_request(player, &note, true)
    }

    // Hypixel answers guild commands in order, so a reply belongs to the oldest accept.
    pub(super) fn joining_reply(&mut self, line: &str) -> Option<Vec<Action>> {
        if !self.awaiting.order().contains(&Waiter::Joining) {
            return None;
        }
        let guild = guild::of(&ACCEPT);
        let player = &self.joining.accepts.front()?.player;
        let (reply, success) =
            replies::answer(guild.succeeded, player, line, self.bridge_account.name())?;
        self.awaiting.done(Waiter::Joining);
        let accept = self.joining.accepts.pop_front()?;
        let reply = (guild.explain)(&accept.player, reply);
        Some(vec![accept_audit(
            accept,
            &reply,
            if success { GREEN } else { RED },
        )])
    }

    pub(super) fn joining_expired(&mut self) -> Vec<Action> {
        self.joining
            .accepts
            .pop_front()
            .map(|accept| accept_audit(accept, NO_ANSWER, YELLOW))
            .into_iter()
            .collect()
    }
}
