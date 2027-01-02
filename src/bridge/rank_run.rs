// The daily run of automatic ranks.
use std::collections::HashSet;
use std::time::{Duration, Instant, SystemTime};

use super::auto_ranks::{AutoRanks, DAY, Judgement};
use super::cards::YELLOW;
use super::log_entry::LogEntry;
use super::lost_ranks::RankOutcome;
use super::member_list::ListWanted;
use super::{Action, AlertKind, Core, Mark, Part, PlayerUuid, Rank, RankRule};

// A run that missed data runs again after this long, instead of a day.
const RUN_AGAIN: Duration = Duration::from_secs(3600);
// How long a run that is due waits for a round of the leaderboards. Each start sets the time of
// the next one, so a run that starts just before its round does so again on each later day, and
// can take the places of the day before.
const ROUND_WAIT: Duration = Duration::from_secs(600);

pub(super) struct Run {
    since: SystemTime,
    // The members whose place the run reads again before it demotes them.
    read_again: HashSet<PlayerUuid>,
}

// What a run has once it waits for no more places.
struct RunResult {
    judgement: Judgement,
    outcomes: Vec<(PlayerUuid, Rank, RankOutcome)>,
}

impl AutoRanks {
    // The start of the run that is on, if one is.
    pub(super) fn run_since(&self) -> Option<SystemTime> {
        self.run.as_ref().map(|run| run.since)
    }

    pub(super) fn mark_read_again(&mut self, uuid: PlayerUuid) {
        if let Some(run) = &mut self.run {
            run.read_again.insert(uuid);
        }
    }

    pub(super) fn marked_read_again(&self, uuid: PlayerUuid) -> bool {
        (self.run.as_ref()).is_some_and(|run| run.read_again.contains(&uuid))
    }
}

impl Core {
    // Hypixel's API policy allows no timer to read the guild or its members, so the run reads only
    // the member list in the game and the Coleweight places.
    pub(super) fn auto_ranks_tick(&mut self, now: Instant) -> Vec<Action> {
        let mut actions = self.rank_graces_tick();
        actions.extend(self.grace_notice_tick(now));
        for draft in self.previewed() {
            let missing = self.judge(&draft, now).places_missing;
            actions.extend(self.fetch_places(&missing, now));
        }
        if !self.settings.auto_ranks() {
            if let Some(since) = self.auto_ranks.run_since() {
                actions.push(self.end_rank_run(Some(since)));
            }
            return actions;
        }
        if self.guild_unconfirmed() {
            // The run that is on goes on after the list of a login, or starts again later.
            if self.guild_refusal().is_some() && self.auto_ranks.run.take().is_some() {
                self.run_ranks_again();
            }
            return actions;
        }
        actions.extend(self.start_rank_run(now));
        let Some(since) = self.auto_ranks.run_since() else {
            return actions;
        };
        if self.member_list_reading() || self.member_list_finding() {
            return actions;
        }
        let rules = self.auto_ranks.rules.clone();
        if let Some(rank) = self.needs_condition(&rules) {
            actions.push(self.end_rank_run(Some(since)));
            let to_do =
                format!("Set a condition for {rank} on the Automatic ranks page in `/config`.");
            actions.push(run_skipped(|entry| {
                (entry.fact("Reason", format!("{rank} needs a condition.")))
                    .fact("What to do", to_do)
            }));
            return actions;
        }
        let (reads, result) = self.rank_run_reads(&rules, since, now);
        actions.extend(reads);
        if let Some(result) = result {
            actions.extend(self.finish_rank_run(&rules, since, result, now));
        }
        actions
    }

    fn start_rank_run(&mut self, now: Instant) -> Option<Action> {
        let wall = self.wall_time(now);
        if self.auto_ranks.run.is_some() || !self.ranks_can_run() || !self.run_due(wall) {
            return None;
        }
        self.auto_ranks.run = Some(Run {
            since: wall,
            read_again: HashSet::new(),
        });
        self.auto_ranks.last_run = Some(wall);
        self.places_run_started(wall);
        self.want_member_list(ListWanted::Fresh, now);
        // A run that is on counts as due in the store, so a restart during it starts it again.
        Some(Action::Save(Part::LastRankRun(None)))
    }

    // The next run is due a day after this time.
    fn end_rank_run(&mut self, last_run: Option<SystemTime>) -> Action {
        self.auto_ranks.run = None;
        self.auto_ranks.last_run = last_run;
        Action::Save(Part::LastRankRun(last_run))
    }

    // Without a last run, such as after new rules, the run waits for nothing.
    fn run_due(&self, wall: SystemTime) -> bool {
        let Some(last) = self.auto_ranks.last_run else {
            return true;
        };
        let since = wall.duration_since(last).unwrap_or_default();
        since >= DAY + ROUND_WAIT
            || (since >= DAY && !self.daily_round_due_within(ROUND_WAIT, wall))
    }

    // None while the run still waits for a place.
    fn rank_run_reads(
        &mut self,
        rules: &[RankRule],
        since: SystemTime,
        now: Instant,
    ) -> (Vec<Action>, Option<RunResult>) {
        let mut actions = Vec::new();
        let mut judgement = self.judge(rules, now);
        let mut outcomes = vec![];
        // A read can end at once, by a kept answer or in a long throttle. So the outcomes count
        // only when no read is missing and none of them asks for another one.
        while !judgement.blocked() {
            if judgement.places_missing.is_empty() {
                outcomes = self.rank_outcomes(rules, &judgement.promotions, since, now);
                if !self.forget_places_of_demotions(&outcomes) {
                    break;
                }
                judgement = self.judge(rules, now);
            }
            actions.extend(self.fetch_places(&judgement.places_missing, now));
            judgement = self.judge(rules, now);
            if !judgement.places_missing.is_empty() {
                return (actions, None);
            }
        }
        let result = RunResult {
            judgement,
            outcomes,
        };
        (actions, Some(result))
    }

    fn finish_rank_run(
        &mut self,
        rules: &[RankRule],
        since: SystemTime,
        result: RunResult,
        now: Instant,
    ) -> Vec<Action> {
        let RunResult {
            mut judgement,
            outcomes,
        } = result;
        if !judgement.complete() {
            // The next run is due a day after the last, so the stored time moves back.
            let mut actions = vec![self.end_rank_run(since.checked_sub(DAY - RUN_AGAIN))];
            if !std::mem::replace(&mut self.auto_ranks.missed, true) {
                let why = (judgement.waiting).unwrap_or("Hybridge couldn't look up every member.");
                actions.push(run_skipped(|entry| {
                    (entry.fact("Reason", why)).fact("Effect", "Hybridge tries again in an hour.")
                }));
            }
            return actions;
        }
        self.auto_ranks.missed = false;
        let mut actions = vec![self.end_rank_run(Some(since))];
        actions.extend(self.places_checked(&judgement.places_failed));
        actions.extend(self.names_left_out(&judgement.left_out));
        (judgement.promotions)
            .retain(|promotion| self.promotion_on_its_way(promotion.uuid).is_none());
        actions.extend(self.promote(judgement.promotions, now));
        let (checked, waits_for) = self.apply_rank_outcomes(outcomes, since, now);
        actions.extend(checked);
        actions.extend(self.ranks_held(rules, waits_for));
        actions
    }

    // A run that is on goes on, and takes the new rules.
    pub(super) fn run_ranks_again(&mut self) {
        if self.auto_ranks.run.is_none() {
            self.auto_ranks.last_run = None;
        }
    }
}

fn run_skipped(facts: impl FnOnce(LogEntry) -> LogEntry) -> Action {
    let entry = LogEntry::new(Mark::PageAutoRanks, "Automatic ranks skipped", YELLOW);
    Action::alert(AlertKind::AutoRanksSkipped, facts(entry))
}
