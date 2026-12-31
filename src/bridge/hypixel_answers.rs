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

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Told {
    Everybody,
    // Only the people who wait. A limit holds the request back, so the answer is a failure that
    // changes no state, and what else needs the request waits on.
    People,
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
        let key = self.key_after_refusal(&question, now);
        // The text of a limit says when to try again, so it goes before the one of a failed read.
        let outcomes = if self.is_limited(&question, now) {
            (self.lookups).ask_despite_failure(question, key, cause, now)
        } else {
            self.lookups.ask(question, key, cause, now)
        };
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

    // For a feature that a failed or a refused read of another one must not hold back.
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
        let key = self.key_after_refusal(&question, now);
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
                Outcome::Answer(answer) => {
                    actions.extend(self.hypixel_answered(*answer, Told::Everybody, now));
                }
            }
        }
        actions
    }

    // Each feature takes the entries that waited for the answer from its own state.
    pub(super) fn hypixel_answered(
        &mut self,
        answer: Answer,
        told: Told,
        now: Instant,
    ) -> Vec<Action> {
        let everybody = told == Told::Everybody;
        match answer {
            Answer::Profile(uuid, read) => {
                let mut actions = self.lookup_answered(uuid, &read, now);
                actions.extend(self.networth_profile(uuid, &read, now));
                actions.extend(self.museum_profile(uuid, &read, now));
                actions.extend(self.garden_profile(uuid, &read, now));
                actions.extend(self.requirements_level_found(uuid, &read, now));
                if everybody {
                    actions.extend(self.join_level_found(uuid, &read, now));
                }
                let sign_ups = self.waitlist.level_checks.asking.collect(uuid);
                if everybody && !sign_ups.is_empty() {
                    self.waitlist.level_checks.read_ended(read.is_ok(), now);
                }
                for sign_up in sign_ups {
                    actions.extend(self.sign_up_level_found(sign_up, uuid, &read, now));
                }
                actions.extend(self.next_rank_profile(uuid, &read, now));
                actions
            }
            Answer::DiscordName(uuid, read) if !everybody => {
                self.profile_link_limited(uuid, &read, now)
            }
            Answer::DiscordName(uuid, read) => {
                let mut actions = self.profile_link_answered(uuid, &read, now);
                actions.extend(self.joined_profile_read(uuid, &read));
                actions.extend(self.profile_name_read(uuid, &read, now));
                actions
            }
            Answer::Session(uuid, Err(text)) | Answer::LastLogout(uuid, Err(text))
                if !everybody =>
            {
                self.seen_limited(uuid, text, now)
            }
            Answer::Session(uuid, session) => self.session_read(uuid, session, now),
            Answer::LastLogout(uuid, logout) => self.last_logout_read(uuid, logout, now),
            Answer::Achievements(uuid, read) => {
                let mut actions = self.commissions_read(uuid, &read, now);
                actions.extend(self.nucleus_read(uuid, &read, now));
                actions
            }
            Answer::GuildOf(uuid, found @ Err(_)) if !everybody => {
                self.guild_of_answered(uuid, &(now, found), now)
            }
            Answer::GuildOf(uuid, guild) => self.guild_of_read(uuid, guild, now),
            Answer::GuildByName(name, found @ Err(_)) if !everybody => {
                self.guild_by_name_answered(&name, &(now, found), now)
            }
            Answer::GuildByName(name, guild) => self.guild_by_name_read(&name, guild, now),
            Answer::Museum(uuid, profile, read) => {
                let mut actions = self.museum_read(uuid, profile, &read, now);
                actions.extend(self.networth_museum(uuid, profile, read, now));
                actions
            }
            Answer::Garden(uuid, profile, read) => self.garden_read(uuid, profile, &read, now),
            Answer::Guild(limited) if !everybody => {
                let state = self.guild_data.state_without_read();
                let limit = limited.err();
                let mut actions = self.answer_top_week(state, limit.as_deref());
                actions.extend(self.answer_guild_experience(state, limit.as_deref(), now));
                actions.extend(self.next_rank_guild(false, now));
                actions
            }
            Answer::Bingo(uuid, read) => self.bingo_read(uuid, &read, now),
            Answer::Guild(read) => {
                let good = read.is_ok();
                let mut actions = self.guild_data_read(read, now);
                actions.extend(self.answer_top_week(self.guild_data.state(), None));
                actions.extend(self.answer_guild_experience(self.guild_data.state(), None, now));
                actions.extend(self.next_rank_guild(good, now));
                actions
            }
        }
    }
}
