use std::time::Instant;

use super::cards::{RED, alert};
use super::fetches::Fetch;
use super::lookups::{OUTSIDE_GUILD, Outcome};
use super::questions::{Answer, Question};
use super::{Action, AlertKind, Cause, Core, PlayerHistoryEntry};

// Nobody waits for an answer asked in the background, so its fetch goes again after a short
// failure.
#[derive(Clone, Copy)]
pub(super) enum Asked {
    BySomebody,
    InBackground,
}

impl Core {
    // A feature keeps its entry in its own state first, because a cached answer comes at once.
    pub(super) fn ask_hypixel(
        &mut self,
        question: Question,
        cause: Cause,
        now: Instant,
    ) -> Vec<Action> {
        self.ask_hypixel_as(question, Asked::BySomebody, cause, now)
    }

    pub(super) fn ask_hypixel_as(
        &mut self,
        question: Question,
        asked: Asked,
        cause: Cause,
        now: Instant,
    ) -> Vec<Action> {
        let key = self.key_for(&question);
        let outcomes = self.lookups.ask(question, key, cause, now);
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

    // For a feature that a failed read of another one must not hold back.
    pub(super) fn ask_hypixel_despite_failure(
        &mut self,
        question: Question,
        cause: Cause,
        now: Instant,
    ) -> Vec<Action> {
        let key = self.key_for(&question);
        let outcomes = (self.lookups).ask_despite_failure(question, key, cause, now);
        self.hypixel_outcomes(outcomes, now)
    }

    // For a kept answer that does not help the person who waits.
    pub(super) fn ask_hypixel_again(
        &mut self,
        question: Question,
        cause: Cause,
        now: Instant,
    ) -> Vec<Action> {
        let key = self.key_for(&question);
        let outcomes = self.lookups.ask_again(question, key, cause, now);
        self.hypixel_outcomes(outcomes, now)
    }

    pub(super) fn hypixel_outcomes(&mut self, outcomes: Vec<Outcome>, now: Instant) -> Vec<Action> {
        let mut actions = Vec::new();
        for outcome in outcomes {
            match outcome {
                Outcome::Fetch(fetch) => {
                    actions.extend(self.fetch_hypixel(fetch, now));
                }
                Outcome::PlayerRead(fetch, body) => {
                    actions.push(Action::KeepPlayerHistory(PlayerHistoryEntry::Answer {
                        fetch,
                        body,
                        at: self.wall_time(now),
                    }));
                }
                Outcome::Alert(text) => {
                    actions.push(Action::alert(AlertKind::ApiKeyRefused, alert(text, RED)));
                }
                Outcome::Refused(fetch, cause) => {
                    if matches!(fetch, Fetch::Guild(_)) && cause == OUTSIDE_GUILD {
                        actions.extend(self.mark_guild_key_elsewhere());
                    }
                    actions.push(Action::LogRefusedFetch { fetch, cause });
                }
                Outcome::Outside(question, cause) => {
                    actions.extend(self.ask_as_outside(question, cause, now));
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
                let mut actions = self.lookup_answered(uuid, &read, now);
                actions.extend(self.networth_profile(uuid, &read, now));
                actions.extend(self.museum_profile(uuid, &read, now));
                actions.extend(self.garden_profile(uuid, &read, now));
                actions.extend(self.join_level_found(uuid, &read, now));
                for sign_up in self.waitlist.level_checks.asking.collect(uuid) {
                    actions.extend(self.sign_up_level_found(sign_up, uuid, &read, now));
                }
                actions.extend(self.next_rank_profile(uuid, &read, now));
                actions
            }
            Answer::DiscordName(uuid, read) => {
                let mut actions = self.profile_link_answered(uuid, &read, now);
                actions.extend(self.joined_profile_read(uuid, &read));
                actions.extend(self.profile_name_read(uuid, &read, now));
                actions
            }
            Answer::Session(uuid, session) => self.session_read(uuid, session, now),
            Answer::LastLogout(uuid, logout) => self.last_logout_read(uuid, logout, now),
            Answer::Achievements(uuid, read) => {
                let mut actions = self.commissions_read(uuid, &read, now);
                actions.extend(self.nucleus_read(uuid, &read, now));
                actions
            }
            Answer::GuildOf(uuid, guild) => self.guild_of_read(uuid, guild, now),
            Answer::GuildByName(name, guild) => self.guild_by_name_read(&name, guild, now),
            Answer::Museum(uuid, profile, read) => {
                let mut actions = self.museum_read(uuid, profile, &read, now);
                actions.extend(self.networth_museum(uuid, profile, read, now));
                actions
            }
            Answer::Garden(uuid, profile, read) => self.garden_read(uuid, profile, &read, now),
            Answer::Bingo(uuid, read) => self.bingo_read(uuid, &read, now),
            Answer::Guild(read) => {
                let good = read.is_ok();
                let mut actions = self.guild_data_read(read, now);
                actions.extend(self.answer_top_week());
                actions.extend(self.answer_guild_experience(now));
                actions.extend(self.next_rank_guild(good, now));
                actions
            }
        }
    }
}
