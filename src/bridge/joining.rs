use std::collections::VecDeque;
use std::time::Instant;

use super::awaiting::{NO_ANSWER, Waiter};
use super::commands::Definition;
use super::commands::guild::{self, ACCEPT, INVITE};
use super::commands::level::SkyBlockLevel;
use super::commands::{replies, result_embed};
use super::embeds::{Embed, GREEN, RED, YELLOW};
use super::waitlist::waiting;
use super::{Action, Core};

// A guild command that the bridge runs without an officer, while it waits for Hypixel's reply.
enum Step {
    // A join request, with why the bridge accepts it, for the audit entry.
    Accept { player: String, reason: String },
    // The invite of a waitlist offer.
    Invite { player: String },
}

impl Step {
    fn player(&self) -> &str {
        match self {
            Step::Accept { player, .. } | Step::Invite { player } => player,
        }
    }

    fn definition(&self) -> &'static Definition {
        match self {
            Step::Accept { .. } => &ACCEPT,
            Step::Invite { .. } => &INVITE,
        }
    }
}

#[derive(Default)]
pub struct Joining {
    steps: VecDeque<Step>,
}

fn accept_audit(player: String, reason: String, reply: &str, color: u32) -> Action {
    Action::audit(Embed {
        fields: vec![
            ("Player".into(), player),
            ("Reason".into(), reason),
            ("Reply".into(), reply.into()),
        ],
        ..result_embed("Auto-accept", "", color)
    })
}

impl Core {
    // The ban check came first, so the player is not banned.
    pub(super) fn join_unbanned(&mut self, player: &str, now: Instant) -> Vec<Action> {
        // The waitlist already let the offer holder in, so auto-accept need not be on.
        if self.offer_of(player).is_some() {
            self.run_step(Step::Accept {
                player: player.into(),
                reason: "Holds an offer from the waitlist.".into(),
            });
            return vec![];
        }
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
        self.run_step(Step::Accept {
            player: player.into(),
            reason,
        });
        vec![]
    }

    pub(super) fn invite_on_own(&mut self, player: &str) {
        self.run_step(Step::Invite {
            player: player.into(),
        });
    }

    fn run_step(&mut self, step: Step) {
        let line = format!("g {} {}", step.definition().name, step.player());
        self.send_queue.push(line.clone());
        self.awaiting.push(Waiter::Joining, &line);
        self.joining.steps.push_back(step);
    }

    fn not_taken(&self, player: &str, why: &str) -> Vec<Action> {
        let note = format!("Auto-accept did not take this player, because {why}.");
        self.join_request(player, &note, true)
    }

    // Hypixel answers guild commands in order, so a reply belongs to the oldest step.
    pub(super) fn joining_reply(&mut self, line: &str) -> Option<Vec<Action>> {
        if !self.awaiting.order().contains(&Waiter::Joining) {
            return None;
        }
        let step = self.joining.steps.front()?;
        let guild = guild::of(step.definition());
        let account = self.bridge_account.name();
        let (reply, success) = replies::answer(guild.succeeded, step.player(), line, account)?;
        self.awaiting.done(Waiter::Joining);
        let step = self.joining.steps.pop_front()?;
        let reply = (guild.explain)(step.player(), reply);
        Some(match step {
            Step::Accept { player, reason } => {
                let color = if success { GREEN } else { RED };
                vec![accept_audit(player, reason, &reply, color)]
            }
            Step::Invite { .. } if success => vec![],
            Step::Invite { player } => {
                self.invite_failed(&player, &format!("Hypixel said: {reply}"), RED)
            }
        })
    }

    pub(super) fn joining_expired(&mut self) -> Vec<Action> {
        match self.joining.steps.pop_front() {
            Some(Step::Accept { player, reason }) => {
                vec![accept_audit(player, reason, NO_ANSWER, YELLOW)]
            }
            Some(Step::Invite { player }) => self.invite_failed(&player, NO_ANSWER, YELLOW),
            None => vec![],
        }
    }
}
