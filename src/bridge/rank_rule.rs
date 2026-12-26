use super::answer_style::thousands;
use super::guild_ranks::Rank;

// A guild rank on the ladder of automatic ranks, with the conditions to reach it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RankRule {
    pub rank: Rank,
    // The least guild experience in the 7 days that Hypixel keeps.
    pub experience: Option<u32>,
    pub days: Option<u32>,
    pub level: Option<u32>,
    // The lowest global coleweight place, where 1 is the best.
    pub place: Option<u32>,
}

impl RankRule {
    pub(super) fn conditions(&self) -> Vec<String> {
        let experience = self
            .experience
            .map(|least| format!("{} guild experience in 7 days", thousands(u64::from(least))));
        let days = self.days.map(|days| match days {
            1 => "1 day in the guild".to_string(),
            days => format!("{days} days in the guild"),
        });
        let level = self.level.map(|level| format!("SkyBlock level {level}"));
        let place = self
            .place
            .map(|place| format!("global place {} or higher", thousands(u64::from(place))));
        [experience, days, level, place]
            .into_iter()
            .flatten()
            .collect()
    }

    pub(super) fn meets(
        &self,
        experience: Option<u64>,
        days: Option<u64>,
        level: Option<u64>,
        place: Option<u32>,
    ) -> bool {
        let at_least = |least: Option<u32>, value: Option<u64>| {
            least.is_none_or(|least| value.is_some_and(|value| value >= u64::from(least)))
        };
        at_least(self.experience, experience)
            && at_least(self.days, days)
            && at_least(self.level, level)
            && (self.place).is_none_or(|lowest| place.is_some_and(|place| place <= lowest))
    }
}

pub(super) fn has_conditions(rule: &RankRule) -> bool {
    !rule.conditions().is_empty()
}
