use std::time::{Instant, SystemTime};

use super::auto_ranks::{DAY, Judgement, RankRule};
use super::commands::level::skyblock_level;
use super::lookups::{Profile, Question};
use super::member_list::Membership;
use super::{Action, Core, Part, PlayerUuid, RowChanges};

// A guild member's SkyBlock level, with the time of Hypixel's answer. The profile stays out of
// the store, which keeps no Hypixel payloads.
#[derive(Debug, Clone, PartialEq)]
pub struct SkyBlockLevel {
    pub uuid: PlayerUuid,
    pub level: u64,
    pub at: SystemTime,
}

impl Core {
    // The UUIDs and the SkyBlock levels that the rules need and nobody asked for yet. In the
    // background, nobody waits for them.
    pub(super) fn fetch_levels(
        &mut self,
        rules: &[RankRule],
        background: bool,
        now: Instant,
    ) -> Vec<Action> {
        let wall = self.wall_time(now);
        let Judgement { wanted, .. } = self.judge(rules, now);
        let mut actions = Vec::new();
        for uuid in wanted {
            let ranks = &self.auto_ranks;
            let fresh = ranks
                .levels
                .get(&uuid)
                .is_some_and(|row| wall.duration_since(row.at).unwrap_or_default() < DAY);
            if fresh || ranks.fetching.contains(&uuid) || ranks.tried.contains(&uuid) {
                continue;
            }
            self.auto_ranks.tried.insert(uuid);
            actions.extend(self.fetch_level(uuid, background, now));
        }
        actions
    }

    fn fetch_level(&mut self, uuid: PlayerUuid, background: bool, now: Instant) -> Vec<Action> {
        self.auto_ranks.fetching.insert(uuid);
        match background {
            true => self.ask_hypixel_in_background(Question::Profile(uuid), now),
            false => self.ask_hypixel(Question::Profile(uuid), now),
        }
    }

    // A player without a SkyBlock profile has level 0. When Hypixel did not answer, the level
    // stays as it was.
    pub(super) fn rank_level_found(
        &mut self,
        uuid: PlayerUuid,
        profile: &Result<Option<Profile>, String>,
        now: Instant,
    ) -> Vec<Action> {
        if !self.auto_ranks.fetching.remove(&uuid) {
            return vec![];
        }
        let level = match profile {
            Ok(Some(profile)) => skyblock_level(&profile.member),
            Ok(None) => 0,
            Err(_) => return vec![],
        };
        let row = SkyBlockLevel {
            uuid,
            level,
            at: self.wall_time(now),
        };
        self.auto_ranks.levels.insert(uuid, row.clone());
        vec![Action::Save(Part::SkyBlockLevels(RowChanges {
            written: vec![row],
            removed: vec![],
        }))]
    }

    // A new member's level is ready for the next run.
    pub(super) fn auto_ranks_joined(&mut self, uuid: PlayerUuid, now: Instant) -> Vec<Action> {
        let level_rule = self
            .auto_ranks
            .rules
            .iter()
            .any(|rule| rule.level.is_some());
        if !self.settings.auto_ranks() || !level_rule || !self.settings.lookups() {
            return vec![];
        }
        self.fetch_level(uuid, true, now)
    }

    // A level stays while its member's membership is not known yet.
    pub(super) fn levels_outside(&mut self) -> Vec<Action> {
        let gone: Vec<PlayerUuid> = (self.auto_ranks.levels.keys().copied())
            .filter(|uuid| self.membership(*uuid) == Membership::Outside)
            .collect();
        self.levels_removed(gone)
    }

    pub(super) fn level_left(&mut self, uuid: PlayerUuid) -> Vec<Action> {
        self.levels_removed(vec![uuid])
    }

    fn levels_removed(&mut self, uuids: Vec<PlayerUuid>) -> Vec<Action> {
        let removed = uuids
            .into_iter()
            .filter(|uuid| self.auto_ranks.levels.remove(uuid).is_some())
            .collect();
        RowChanges::removed(removed, Part::SkyBlockLevels)
    }
}
