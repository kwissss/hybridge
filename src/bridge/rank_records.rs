use std::collections::{HashMap, HashSet};
use std::time::Instant;

use super::chat_line::Notification;
use super::guild_commands::Outcome;
use super::member_list::Membership;
use super::send_queue::LineId;
use super::{Action, Core, Part, PlayerUuid, Rank, RowChanges};

mod demotions;
mod given_ranks;
mod grace_notices;
mod grace_periods;
mod holds;

pub use demotions::PendingDemotion;
pub use given_ranks::GivenRank;
pub use grace_periods::GracePeriod;
pub(super) use grace_periods::RunChanges;

// What the bridge keeps about the ranks of members. Only this module and its submodules change or
// save the records.
#[derive(Default)]
pub(super) struct RankRecords {
    // The members whom somebody demoted since their last promotion.
    holds: HashSet<PlayerUuid>,
    // The line and the rank of each promotion by a run or a check, which can still wait in the
    // send queue.
    promoting: HashMap<PlayerUuid, (LineId, Rank)>,
    adopted: bool,
    given: HashMap<PlayerUuid, Rank>,
    graces: HashMap<PlayerUuid, GracePeriod>,
    pending: HashMap<PlayerUuid, PendingDemotion>,
    lines: HashMap<PlayerUuid, demotions::DemotionLine>,
    notices: grace_notices::GraceNotices,
}

fn sorted<T>(rows: &HashMap<PlayerUuid, T>) -> Vec<PlayerUuid> {
    let mut uuids: Vec<PlayerUuid> = rows.keys().copied().collect();
    uuids.sort();
    uuids
}

fn written<T>(rows: Vec<T>, part: impl FnOnce(RowChanges<T>) -> Part) -> Option<Action> {
    (!rows.is_empty()).then(|| {
        Action::Save(part(RowChanges {
            written: rows,
            removed: vec![],
        }))
    })
}

impl RankRecords {
    pub(super) fn new(
        holds: Vec<PlayerUuid>,
        adopted: bool,
        given: Vec<GivenRank>,
        graces: Vec<GracePeriod>,
        pending: Vec<PendingDemotion>,
    ) -> Self {
        Self {
            holds: holds.into_iter().collect(),
            adopted,
            given: (given.into_iter())
                .map(|row| (row.uuid, row.rank))
                .collect(),
            graces: (graces.into_iter()).map(|row| (row.uuid, row)).collect(),
            pending: (pending.into_iter()).map(|row| (row.uuid, row)).collect(),
            ..Self::default()
        }
    }

    pub(super) fn promotion_queued(&mut self, uuid: PlayerUuid, queued: LineId, to: Rank) {
        self.promoting.insert(uuid, (queued, to));
    }

    pub(super) fn promotion_answered(&mut self, uuid: PlayerUuid, outcome: &Outcome) {
        if !matches!(outcome, Outcome::Answered(_)) {
            // A later promotion of the member to the same rank is then somebody else's.
            self.promoting.remove(&uuid);
        }
    }
}

impl Core {
    // The rank that a run or a check gives the member, until Hypixel answers the line.
    pub(super) fn promotion_on_its_way(&self, uuid: PlayerUuid) -> Option<&Rank> {
        let (queued, to) = self.rank_records.promoting.get(&uuid)?;
        self.runner.in_flight(*queued).then_some(to)
    }

    // The line of a rank change names nobody who made it, so a change that the bridge sent is
    // told by the member and the new rank.
    pub(super) fn rank_moved(
        &mut self,
        kind: Notification,
        uuid: PlayerUuid,
        now: Instant,
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        match kind {
            Notification::Promoted | Notification::Demoted => {
                let rank = self.listed_rank(uuid).cloned();
                if let Some(rank) = &rank
                    && self.demotion_went_out(uuid, rank)
                {
                    return self.demotion_confirmed(uuid, now);
                }
                let own = match self.rank_records.promoting.remove(&uuid) {
                    Some((queued, to)) => {
                        let own =
                            rank.as_ref() == Some(&to) && !self.runner.waits_to_go_out(queued);
                        // The promotion was chosen for the old rank. Later, it would undo a
                        // demotion, or lower a member whom an officer promoted higher.
                        self.withdraw(queued);
                        own
                    }
                    None => false,
                };
                actions.extend(self.given_rank_changed(uuid, rank.filter(|_| own)));
            }
            Notification::LeftGuild | Notification::Kicked | Notification::JoinedGuild => {
                actions.extend(self.given_rank_changed(uuid, None));
            }
            _ => {}
        }
        actions.extend(self.rank_hold_notification(kind, uuid));
        actions
    }

    // The list shows the rank changes and the leaves that the bridge did not see.
    pub(super) fn rank_records_listed(&mut self, now: Instant) -> Vec<Action> {
        let mut actions = self.holds_outside();
        actions.extend(self.demotions_listed(now));
        let changed = |uuid: &PlayerUuid, rank: &Rank| match self.listed_rank(*uuid) {
            Some(listed) => listed != rank,
            None => self.sure_membership(*uuid) == Membership::Outside,
        };
        let records = &self.rank_records;
        let mut taken = sorted(&records.given);
        taken.retain(|uuid| changed(uuid, &records.given[uuid]));
        let mut ended = sorted(&records.graces);
        ended.retain(|uuid| changed(uuid, &records.graces[uuid].rank));
        actions.extend(self.end_graces(ended));
        actions.extend(self.rank_records.take(taken));
        actions
    }
}
