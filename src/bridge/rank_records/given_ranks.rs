use super::{RankRecords, sorted, written};
use crate::bridge::{Action, Core, Part, PlayerUuid, Rank, RowChanges};

// The last rank that automatic ranks gave or adopted for a member. Any other rank on the ladder
// was given by hand.
#[derive(Debug, Clone, PartialEq)]
pub struct GivenRank {
    pub uuid: PlayerUuid,
    pub rank: Rank,
}

impl RankRecords {
    pub(in crate::bridge) fn adopted(&self) -> bool {
        self.adopted
    }

    // Whether the member's rank is the bridge's own, not one given by hand.
    pub(in crate::bridge) fn gave(&self, uuid: PlayerUuid, rank: &Rank) -> bool {
        self.given.get(&uuid) == Some(rank)
    }

    pub(super) fn give(&mut self, uuid: PlayerUuid, rank: Rank) -> Option<Action> {
        if self.gave(uuid, &rank) {
            return None;
        }
        self.given.insert(uuid, rank.clone());
        written(vec![GivenRank { uuid, rank }], Part::GivenRanks)
    }

    pub(super) fn take(&mut self, uuids: Vec<PlayerUuid>) -> Vec<Action> {
        let taken = (uuids.into_iter())
            .filter(|uuid| self.given.remove(uuid).is_some())
            .collect();
        RowChanges::removed(taken, Part::GivenRanks)
    }
}

impl Core {
    pub(in crate::bridge) fn forget_given_ranks(&mut self) -> Vec<Action> {
        if !self.rank_records.adopted {
            return vec![];
        }
        self.rank_records.adopted = false;
        let mut actions = vec![Action::Save(Part::RanksAdopted(false))];
        actions.extend(self.end_graces(sorted(&self.rank_records.graces)));
        let given = sorted(&self.rank_records.given);
        actions.extend(self.rank_records.take(given));
        actions
    }

    // The ranks count as the bridge's own, so nobody loses one without a grace period.
    pub(in crate::bridge) fn adopt_ranks(&mut self) -> Vec<Action> {
        if !self.member_list_known() {
            return vec![];
        }
        let mut adopted = Vec::new();
        for member in self.listed_members() {
            let Some(rank) = member.rank else {
                continue;
            };
            match member.uuid {
                Some(uuid) if !self.bridge_account.is(uuid) => adopted.push(GivenRank {
                    uuid,
                    rank: rank.clone(),
                }),
                Some(_) => {}
                None if self.auto_ranks.rules.iter().any(|rule| rule.rank == *rank)
                    && !self.member_list_has_old_name(member.name.plain()) =>
                {
                    return vec![];
                }
                None => {}
            }
        }
        adopted.sort_by_key(|given| given.uuid);
        self.rank_records.adopted = true;
        self.rank_records.given = (adopted.iter())
            .map(|given| (given.uuid, given.rank.clone()))
            .collect();
        let mut actions: Vec<Action> = written(adopted, Part::GivenRanks).into_iter().collect();
        actions.push(Action::Save(Part::RanksAdopted(true)));
        actions
    }

    // The bridge gave the member this rank, or somebody else changed it or the member left.
    pub(super) fn given_rank_changed(
        &mut self,
        uuid: PlayerUuid,
        own: Option<Rank>,
    ) -> Vec<Action> {
        let mut actions = self.end_graces(vec![uuid]);
        match own {
            Some(rank) if self.rank_records.adopted => {
                actions.extend(self.rank_records.give(uuid, rank));
            }
            _ => actions.extend(self.rank_records.take(vec![uuid])),
        }
        actions
    }
}
