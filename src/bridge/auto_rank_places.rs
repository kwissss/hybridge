use std::time::{Instant, SystemTime};

use super::cards::YELLOW;
use super::log_entry::LogEntry;
use super::lost_ranks::RankOutcome;
use super::shown_name::ShownName;
use super::sync_runs::first_named;
use super::{Action, AlertKind, Core, Mark, PlayerUuid, Rank};

impl Core {
    // A round that is on goes on, and the run takes its places.
    pub(super) fn places_run_started(&mut self, wall: SystemTime) {
        if !self.coleweight_rounds.running() {
            self.global_places.reads_started(wall);
        }
    }

    // For a new preview. A run that is on keeps its limit, and a round reads nobody twice.
    pub(super) fn retry_places(&mut self) {
        if self.coleweight_rounds.running() {
            return;
        }
        self.global_places.retry_failed();
        if self.auto_ranks.run_since().is_none() {
            self.global_places.forget_waits();
        }
    }

    // A kept place can be almost a day old, and the member can have turned the API on or climbed
    // since. So right before a demotion, the run forgets the place once and reads it like a missing
    // one. Gives whether it forgot any.
    pub(super) fn forget_places_of_demotions(
        &mut self,
        outcomes: &[(PlayerUuid, Rank, RankOutcome)],
    ) -> bool {
        let mut forgot = false;
        for (uuid, _, outcome) in outcomes {
            if matches!(outcome, RankOutcome::ReadAgain) {
                self.global_places.forget(*uuid);
                self.auto_ranks.mark_read_again(*uuid);
                forgot = true;
            }
        }
        forgot
    }

    // For automatic ranks, which wait for a round that is on, because it reads their members too.
    pub(super) fn fetch_places(&mut self, missing: &[PlayerUuid], now: Instant) -> Vec<Action> {
        if self.coleweight_rounds.running() {
            return vec![];
        }
        self.read_place(missing, now)
    }

    // One alert until a run goes through without a failed read.
    pub(super) fn places_checked(&mut self, failed: &[ShownName]) -> Option<Action> {
        let alerted = std::mem::replace(&mut self.auto_ranks.places_alerted, !failed.is_empty());
        if failed.is_empty() || alerted {
            return None;
        }
        let names = first_named(failed.iter().map(ToString::to_string).collect());
        let entry = LogEntry::new(Mark::PageAutoRanks, "Coleweight not checked", YELLOW)
            .fact("Members", names)
            .fact(
                "Effect",
                "They stay at their rank. The next daily run tries again.",
            );
        Some(Action::alert(AlertKind::AutoRanksUnchecked, entry))
    }
}
