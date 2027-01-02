use std::fmt::Display;

use super::answer_style::{decimals, thousands};
use super::coleweight::{Reading, no_answer};
use super::commands::coleweight::COLEWEIGHT;
use super::guild_minimums::{LevelAnswer, PlaceAnswer};
use super::{Core, Mark};

// The line about one requirement of the guild, or one condition of a rank, after its mark, such as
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
    place_line_with(answer, None, why)
}

// With the Coleweight that the player still needs for the place.
pub(super) fn place_line_with(
    answer: &PlaceAnswer,
    missing: Option<f64>,
    why: &str,
) -> Option<RequirementLine> {
    let is = |place: u32| format!("is **#{}**", thousands(place.into()));
    Some(match answer {
        PlaceAnswer::NoMinimum => return None,
        PlaceAnswer::Met { place, lowest } => {
            compared(Mark::Success, asked_place(*lowest), is(*place))
        }
        PlaceAnswer::NotMet { place, lowest } => {
            let short = missing.map_or_else(String::new, |missing| {
                format!(", {} Coleweight short", decimals(missing))
            });
            compared(Mark::Error, asked_place(*lowest), is(*place) + &short)
        }
        PlaceAnswer::HiddenApi { lowest } => compared(
            Mark::Warning,
            asked_place(*lowest),
            "SkyBlock API is hidden",
        ),
        PlaceAnswer::Failed { lowest } => not_checked(asked_place(*lowest), why),
    })
}

// The line about a number such as the days in the guild. `has` is None while it is not known.
pub(super) fn count_line(
    asked: String,
    least: u32,
    has: Option<u64>,
    why: &str,
) -> RequirementLine {
    match has {
        Some(has) => {
            let met = has >= u64::from(least);
            let mark = if met { Mark::Success } else { Mark::Error };
            compared(mark, asked, format!("has **{}**", thousands(has)))
        }
        None => not_checked(asked, why),
    }
}

pub(super) fn asked_level(min: u32) -> String {
    format!("SkyBlock level {}", thousands(min.into()))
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

impl Core {
    // Why the Coleweight place is missing after this reading, for `place_line`.
    pub(super) fn no_place_reason(&self, reading: &Reading) -> String {
        self.switched_off(&COLEWEIGHT)
            .or(reading.found().err())
            .unwrap_or_else(no_answer)
    }
}
