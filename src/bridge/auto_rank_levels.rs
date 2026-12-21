use std::time::{Instant, SystemTime};

use super::auto_ranks::{DAY, Judgement, RankRule};
use super::commands::level::skyblock_level;
use super::lookups::{Profile, Question};
use super::member_list::Membership;
use super::{Action, Core, Part, PlayerUuid};

// A guild member's SkyBlock level, with the time of Hypixel's answer. The profile stays out of
// the store, which keeps no Hypixel payloads.
#[derive(Debug, Clone, PartialEq)]
pub struct SkyBlockLevel {
    pub uuid: PlayerUuid,
    pub level: u64,
    pub at: SystemTime,
}

// The rows of SkyBlock levels that changed since the last save.
#[derive(Debug, Clone, PartialEq)]
pub struct LevelChanges {
    pub written: Vec<SkyBlockLevel>,
    pub removed: Vec<PlayerUuid>,
}

impl Core {
    // The UUIDs and the SkyBlock levels that the rules need and nobody asked for yet.
    pub(super) fn fetch_levels(&mut self, rules: &[RankRule], now: Instant) -> Vec<Action> {
        let wall = self.wall_time(now);
        let Judgement { wanted, .. } = self.judge(rules, now);
        let mut actions = Vec::new();
        for uuid in wanted {
            let ranks = &self.auto_ranks;
            let fresh = ranks
                .levels
                .get(&uuid)
                .is_some_and(|(_, at)| wall.duration_since(*at).unwrap_or_default() < DAY);
            if fresh || ranks.fetching.contains(&uuid) || ranks.tried.contains(&uuid) {
                continue;
            }
            self.auto_ranks.tried.insert(uuid);
            actions.extend(self.fetch_level(uuid, now));
        }
        actions
    }

    fn fetch_level(&mut self, uuid: PlayerUuid, now: Instant) -> Vec<Action> {
        self.auto_ranks.fetching.insert(uuid);
        self.ask_hypixel(Question::Profile(uuid), now)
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
        let at = self.wall_time(now);
        self.auto_ranks.levels.insert(uuid, (level, at));
        let written = vec![SkyBlockLevel { uuid, level, at }];
        vec![Action::Save(Part::SkyBlockLevels(LevelChanges {
            written,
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
        self.fetch_level(uuid, now)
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
        let mut removed: Vec<PlayerUuid> = uuids
            .into_iter()
            .filter(|uuid| self.auto_ranks.levels.remove(uuid).is_some())
            .collect();
        if removed.is_empty() {
            return vec![];
        }
        removed.sort();
        vec![Action::Save(Part::SkyBlockLevels(LevelChanges {
            written: vec![],
            removed,
        }))]
    }
}
