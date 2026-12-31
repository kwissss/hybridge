use std::time::Instant;

use super::auto_ranks::{Climb, Promotion};
use super::requester::Caller;
use super::{Action, Core, PlayerUuid, Rank};

// What the reads for one !nextrank gave. A value that did not come is None, so that no kept one
// counts.
#[derive(Default)]
pub(super) struct ReadValues {
    pub(super) level: Option<u64>,
    pub(super) experience: Option<u64>,
    pub(super) place: Option<u32>,
}

impl Core {
    pub(super) fn checked_climb(
        &self,
        uuid: PlayerUuid,
        read: &ReadValues,
        now: Instant,
    ) -> Option<Climb<'_>> {
        let mut climb = self.climb(&self.auto_ranks.rules, uuid, now)?;
        if let Climb::Rises(prospects) = &mut climb {
            prospects.level = read.level;
            prospects.experience = read.experience;
            prospects.place = read.place.filter(|_| self.settings.coleweight());
        }
        Some(climb)
    }

    // The rank that the member gets now, if any. The entry about it names `by`.
    pub(super) fn promote_checked(
        &mut self,
        uuid: PlayerUuid,
        read: &ReadValues,
        by: Caller,
        now: Instant,
    ) -> (Option<Rank>, Vec<Action>) {
        if let Some(rank) = self.promotion_on_its_way(uuid) {
            return (Some(rank.clone()), vec![]);
        }
        let Some(promotion) = self.checked_promotion(uuid, read, by, now) else {
            return (None, vec![]);
        };
        let to = promotion.to.clone();
        (Some(to), self.promote(vec![promotion], now))
    }

    fn checked_promotion(
        &self,
        uuid: PlayerUuid,
        read: &ReadValues,
        by: Caller,
        now: Instant,
    ) -> Option<Promotion> {
        if !self.ranks_can_run() || self.needs_condition(&self.auto_ranks.rules).is_some() {
            return None;
        }
        let Climb::Rises(prospects) = self.checked_climb(uuid, read, now)? else {
            return None;
        };
        let (to, rule) = prospects.best()?;
        let promotion = Promotion {
            uuid,
            name: self.shown_name(&uuid),
            from: self.listed_rank(uuid)?.clone(),
            to: self.guild_ranks().rank(to).clone(),
            rule: rule.clone(),
            by: Some(by),
        };
        self.rank_line(&promotion.name, promotion.uuid, &promotion.to)
            .ok()?;
        Some(promotion)
    }
}
