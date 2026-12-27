use std::time::SystemTime;

use super::{GivenRank, RankRecords, sorted, written};
use crate::bridge::{Action, Core, Part, PlayerUuid, Rank, RowChanges};

// The time that a member keeps a rank whose place they lost.
#[derive(Debug, Clone, PartialEq)]
pub struct GracePeriod {
    pub uuid: PlayerUuid,
    pub rank: Rank,
    // The place that the rank asked for at the last run.
    pub place: u32,
    pub until: SystemTime,
    // When the read came that first met the place again. A miss clears it.
    pub met: Option<SystemTime>,
}

// All the rows that a run changes, so that each table gets one save.
#[derive(Default)]
pub(in crate::bridge) struct RunChanges {
    pub(in crate::bridge) given: Vec<GivenRank>,
    pub(in crate::bridge) graces: Vec<GracePeriod>,
    // The members whose grace period ends without a demotion.
    pub(in crate::bridge) ended: Vec<PlayerUuid>,
}

impl RankRecords {
    pub(in crate::bridge) fn grace(&self, uuid: PlayerUuid) -> Option<&GracePeriod> {
        self.graces.get(&uuid)
    }

    // By UUID.
    pub(in crate::bridge) fn graces(&self) -> Vec<&GracePeriod> {
        let uuids = sorted(&self.graces).into_iter();
        uuids.map(|uuid| &self.graces[&uuid]).collect()
    }

    pub(in crate::bridge) fn run_changed(&mut self, changes: RunChanges) -> Vec<Action> {
        let RunChanges {
            given,
            graces,
            ended,
        } = changes;
        (self.given).extend(given.iter().map(|row| (row.uuid, row.rank.clone())));
        (self.graces).extend(graces.iter().map(|row| (row.uuid, row.clone())));
        let mut actions: Vec<Action> = written(given, Part::GivenRanks).into_iter().collect();
        actions.extend(written(graces, Part::GracePeriods));
        actions.extend(self.end(ended));
        actions
    }

    pub(super) fn end(&mut self, uuids: Vec<PlayerUuid>) -> Vec<Action> {
        let ended = (uuids.into_iter())
            .filter(|uuid| self.graces.remove(uuid).is_some())
            .collect();
        RowChanges::removed(ended, Part::GracePeriods)
    }
}

impl Core {
    // A demotion whose line still waits goes with its grace period. A line that is out gets its
    // answer, but a refusal for speed doesn't send it again.
    pub(in crate::bridge) fn end_graces(&mut self, uuids: Vec<PlayerUuid>) -> Vec<Action> {
        let mut actions = self.withdraw_demotions(&uuids);
        actions.extend(self.rank_records.end(uuids));
        actions
    }
}
