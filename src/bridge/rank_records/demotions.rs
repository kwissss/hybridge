use std::time::Instant;

use super::{RankRecords, sorted, written};
use crate::bridge::answer_style::thousands;
use crate::bridge::coleweight::top;
use crate::bridge::guild_commands::Outcome;
use crate::bridge::member_list::{ListWanted, Membership};
use crate::bridge::runner::STOPPED;
use crate::bridge::send_queue::LineId;
use crate::bridge::{Action, Core, Part, PlayerUuid, Rank, RowChanges};

// An automatic demotion, from before its line goes out until Hypixel confirms it.
#[derive(Debug, Clone, PartialEq)]
pub struct PendingDemotion {
    pub uuid: PlayerUuid,
    pub from: Rank,
    pub to: Rank,
    // The place that the old rank asked for.
    pub needed: u32,
    // The member's place, or None while their SkyBlock API was hidden.
    pub place: Option<u32>,
}

impl PendingDemotion {
    // For the audit entry.
    pub(in crate::bridge) fn reason(&self) -> String {
        let why = match self.place {
            Some(place) => format!("theirs is {}", thousands(place.into())),
            None => "their SkyBlock API is hidden".into(),
        };
        let needed = top(self.needed);
        format!(
            "From {} to {}, because {} asks for a coleweight place in {needed}, and {why}.",
            self.from, self.to, self.from
        )
    }
}

// A line of a demotion that this process sent or will send.
pub(super) struct DemotionLine {
    queued: LineId,
    // Hypixel's answer came, and its audit entry went out.
    answered: bool,
}

impl RankRecords {
    // Whether a demotion of the member waits in the queue or for its confirmation.
    pub(in crate::bridge) fn demoting(&self, uuid: PlayerUuid) -> bool {
        self.lines.contains_key(&uuid)
    }

    pub(super) fn demotions_unconfirmed(&self) -> bool {
        !self.lines.is_empty()
    }

    pub(in crate::bridge) fn demotion_queued(
        &mut self,
        demotion: PendingDemotion,
        queued: LineId,
    ) -> Vec<Action> {
        let line = DemotionLine {
            queued,
            answered: false,
        };
        self.lines.insert(demotion.uuid, line);
        self.pending.insert(demotion.uuid, demotion.clone());
        (written(vec![demotion], Part::PendingDemotions).into_iter()).collect()
    }

    fn settled(&mut self, uuids: Vec<PlayerUuid>) -> Vec<Action> {
        let settled = (uuids.into_iter())
            .filter(|uuid| self.pending.remove(uuid).is_some())
            .collect();
        RowChanges::removed(settled, Part::PendingDemotions)
    }
}

impl Core {
    // Without an answer, Hypixel can still have made the change, which the member list then shows.
    pub(in crate::bridge) fn demotion_answered(
        &mut self,
        uuid: PlayerUuid,
        outcome: &Outcome,
        now: Instant,
    ) -> Vec<Action> {
        match outcome {
            Outcome::Answered(_) => {
                if let Some(line) = self.rank_records.lines.get_mut(&uuid) {
                    line.answered = true;
                }
                return vec![];
            }
            Outcome::Failed(reason) if reason == STOPPED => {}
            Outcome::Failed(_) | Outcome::Forbidden(_) => {
                self.rank_records.lines.remove(&uuid);
                return self.rank_records.settled(vec![uuid]);
            }
            Outcome::NoAnswer => self.want_member_list(ListWanted::Fresh, now),
        }
        self.rank_records.lines.remove(&uuid);
        vec![]
    }

    // Whether the bridge sent the demotion of this member to this rank, also before a restart.
    pub(super) fn demotion_went_out(&self, uuid: PlayerUuid, rank: &Rank) -> bool {
        let records = &self.rank_records;
        (records.pending.get(&uuid)).is_some_and(|demotion| demotion.to == *rank)
            && !(records.lines.get(&uuid))
                .is_some_and(|line| self.runner.waits_to_go_out(line.queued))
    }

    pub(super) fn demotion_confirmed(&mut self, uuid: PlayerUuid, now: Instant) -> Vec<Action> {
        let Some(demotion) = self.rank_records.pending.get(&uuid).cloned() else {
            return vec![];
        };
        let line = self.rank_records.lines.remove(&uuid);
        let mut actions = Vec::new();
        if self.rank_records.adopted {
            actions.extend(self.rank_records.give(uuid, demotion.to.clone()));
        }
        actions.extend(self.rank_records.end(vec![uuid]));
        actions.extend(self.rank_records.settled(vec![uuid]));
        if !line.is_some_and(|line| line.answered) {
            actions.push(self.demotion_entry(&demotion));
        }
        actions.extend(self.tell_of_demotion(&demotion, now));
        actions
    }

    pub(super) fn withdraw_demotions(&mut self, uuids: &[PlayerUuid]) -> Vec<Action> {
        let mut withdrawn = Vec::new();
        for uuid in uuids {
            let Some(queued) = self.rank_records.lines.get(uuid).map(|line| line.queued) else {
                continue;
            };
            if self.runner.waits_to_go_out(queued) {
                self.rank_records.lines.remove(uuid);
                withdrawn.push(*uuid);
            }
            self.withdraw(queued);
        }
        self.rank_records.settled(withdrawn)
    }

    // The list shows what became of a demotion that Hypixel did not answer. A line that is out gets
    // its own answer.
    pub(super) fn demotions_listed(&mut self, now: Instant) -> Vec<Action> {
        let mut actions = Vec::new();
        for uuid in sorted(&self.rank_records.pending) {
            if self.rank_records.lines.contains_key(&uuid) {
                continue;
            }
            match self.listed_rank(uuid) {
                Some(rank) if self.demotion_went_out(uuid, rank) => {
                    actions.extend(self.demotion_confirmed(uuid, now));
                }
                None if self.sure_membership(uuid) != Membership::Outside => {}
                _ => actions.extend(self.rank_records.settled(vec![uuid])),
            }
        }
        actions
    }
}
