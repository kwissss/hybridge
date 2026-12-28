use std::time::Instant;

use super::cards::{RED, alert};
use super::lookups::{Answer, Outcome, Question};
use super::{Action, AlertKind, Core};

// Nobody waits for an answer asked in the background, so its fetch goes again after a short
// failure.
#[derive(Clone, Copy)]
pub(super) enum Asked {
    BySomebody,
    InBackground,
}

impl Core {
    // A feature keeps its entry in its own state first, because a cached answer comes at once.
    pub(super) fn ask_hypixel(&mut self, question: Question, now: Instant) -> Vec<Action> {
        let outcomes = self.lookups.ask(question, now);
        self.hypixel_outcomes(outcomes, now)
    }

    pub(super) fn asked_outcomes(
        &mut self,
        outcomes: Vec<Outcome>,
        asked: Asked,
        now: Instant,
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        let mut rest = Vec::new();
        for outcome in outcomes {
            match (outcome, asked) {
                (Outcome::Fetch(fetch), Asked::InBackground) => {
                    actions.extend(self.fetch_hypixel_in_background(fetch, now));
                }
                (outcome, _) => rest.push(outcome),
            }
        }
        actions.extend(self.hypixel_outcomes(rest, now));
        actions
    }

    pub(super) fn hypixel_outcomes(&mut self, outcomes: Vec<Outcome>, now: Instant) -> Vec<Action> {
        let mut actions = Vec::new();
        for outcome in outcomes {
            match outcome {
                Outcome::Fetch(fetch) => actions.extend(self.fetch(fetch, now)),
                Outcome::Alert(text) => {
                    actions.push(Action::alert(AlertKind::ApiKeyRefused, alert(text, RED)));
                }
                Outcome::Answer(answer) => actions.extend(self.hypixel_answered(*answer, now)),
            }
        }
        actions
    }

    // Each feature takes the entries that waited for the answer from its own state.
    fn hypixel_answered(&mut self, answer: Answer, now: Instant) -> Vec<Action> {
        match answer {
            Answer::Profile(uuid, read) => {
                let at = read.as_ref().map_or(now, |read| read.at);
                let profile = read.map(|read| read.found);
                let mut actions = self.lookup_answered(uuid, &profile);
                actions.extend(self.networth_profile(uuid, &profile, now));
                actions.extend(self.join_level_found(uuid, &profile, now));
                for sign_up in self.waitlist.level_checks.asking.collect(uuid) {
                    actions.extend(self.sign_up_level_found(sign_up, uuid, &profile, at, now));
                }
                actions.extend(self.rank_level_found(uuid, &profile, at));
                // After the run took the same answer, so its level is not saved twice.
                actions.extend(self.next_rank_profile(uuid, &profile, at, now));
                actions
            }
            Answer::DiscordName(uuid, read) => {
                let mut actions = self.profile_link_answered(uuid, &read);
                actions.extend(self.profile_name_read(uuid, &read, now));
                let named = read.map(|read| read.found);
                actions.extend(self.auto_link_answered(uuid, named, now));
                actions
            }
            Answer::Session(uuid, session) => self.session_read(uuid, session, now),
            Answer::LastLogout(uuid, logout) => self.last_logout_read(uuid, logout, now),
            Answer::Museum(uuid, read) => self.museum_read(uuid, read.map(|read| read.found), now),
            Answer::Guild(read) => {
                let good = read.is_ok();
                let mut actions = self.guild_data_read(read, now);
                actions.extend(self.answer_top_week());
                actions.extend(self.next_rank_guild(good, now));
                actions
            }
        }
    }
}
