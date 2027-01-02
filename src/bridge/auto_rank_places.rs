use std::time::{Instant, SystemTime};

use super::auto_ranks::UnreadPlace;
use super::cards::YELLOW;
use super::coleweight::Unread;
use super::log_entry::LogEntry;
use super::lost_ranks::RankOutcome;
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

    // For a run that goes through. A failed read gets one alert until a run has none. A member
    // without a Coleweight gets one until a run can read their place or does not judge them.
    pub(super) fn places_checked(&mut self, unread: &[UnreadPlace]) -> Vec<Action> {
        let (refused, failed): (Vec<&UnreadPlace>, Vec<&UnreadPlace>) =
            (unread.iter()).partition(|member| matches!(member.why, Unread::Refused));
        let mut entries = Vec::new();
        let alerted = std::mem::replace(&mut self.auto_ranks.places_alerted, !failed.is_empty());
        if !failed.is_empty() && !alerted {
            entries.push(not_checked(&failed).fact(
                "Effect",
                "They stay at their rank. The next daily run tries again.",
            ));
        }
        let alerted = &mut self.auto_ranks.without_coleweight;
        alerted.retain(|uuid| unread.iter().any(|member| member.uuid == *uuid));
        let new: Vec<&UnreadPlace> = (refused.into_iter())
            .filter(|member| alerted.insert(member.uuid))
            .collect();
        if !new.is_empty() {
            let reason =
                "ninjune.dev has no Coleweight for them. They may have no SkyBlock profile.";
            let entry = not_checked(&new).fact("Reason", reason);
            entries.push(entry.fact("Effect", "They stay at their rank."));
        }
        (entries.into_iter())
            .map(|entry| Action::alert(AlertKind::AutoRanksUnchecked, entry))
            .collect()
    }
}

fn not_checked(members: &[&UnreadPlace]) -> LogEntry {
    let names = members.iter().map(|member| member.name.to_string());
    LogEntry::new(Mark::PageAutoRanks, "Coleweight not checked", YELLOW)
        .fact("Members", first_named(names.collect()))
}
