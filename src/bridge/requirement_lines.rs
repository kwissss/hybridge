use std::fmt::Display;

use super::Mark;
use super::answer_style::thousands;
use super::guild_minimums::{LevelAnswer, PlaceAnswer};

// The line about one requirement of the guild, after its mark, such as
// "SkyBlock level 300 (has **312**)". The caller escapes the reasons of failed checks.
pub(super) type RequirementLine = (Mark, String);

// None without a minimum level.
pub(super) fn level_line(answer: &LevelAnswer, why: &str) -> Option<RequirementLine> {
    let has = |level: u64| format!("has **{}**", thousands(level));
    Some(match answer {
        LevelAnswer::NoMinimum => return None,
        LevelAnswer::Met { level, min } => compared(Mark::Success, asked_level(*min), has(*level)),
        LevelAnswer::Below { level, min } => compared(Mark::Error, asked_level(*min), has(*level)),
        LevelAnswer::NoProfile { min } => {
            compared(Mark::Error, asked_level(*min), "no SkyBlock profile")
        }
        LevelAnswer::Failed { min } => not_checked(asked_level(*min), why),
    })
}

// None without a maximum place.
pub(super) fn place_line(answer: &PlaceAnswer, why: &str) -> Option<RequirementLine> {
    let is = |place: u32| format!("is **#{}**", thousands(place.into()));
    Some(match answer {
        PlaceAnswer::NoMinimum => return None,
        PlaceAnswer::Met { place, lowest } => {
            compared(Mark::Success, asked_place(*lowest), is(*place))
        }
        PlaceAnswer::NotMet { place, lowest } => {
            compared(Mark::Error, asked_place(*lowest), is(*place))
        }
        PlaceAnswer::HiddenApi { lowest } => compared(
            Mark::Warning,
            asked_place(*lowest),
            "SkyBlock API is hidden",
        ),
        PlaceAnswer::Failed { lowest } => not_checked(asked_place(*lowest), why),
    })
}

pub(super) fn asked_level(min: u16) -> String {
    format!("SkyBlock level {min}")
}

pub(super) fn asked_place(lowest: u32) -> String {
    format!("Top {} in Coleweight", thousands(lowest.into()))
}

fn compared(mark: Mark, asked: String, value: impl Display) -> RequirementLine {
    (mark, format!("{asked} ({value})"))
}

fn not_checked(asked: String, why: &str) -> RequirementLine {
    (Mark::Warning, format!("{asked} (not checked). {why}"))
}
