use std::time::Instant;

use serde_json::Value;

use super::floor::{FLOORS, floor_lookup};
use super::profile_lookups::lookup;
use super::skyblock::{
    Answer, Levels, amount, average_level, experience, level_answer, level_list, level_of, pick,
    pridge_level, word,
};
use super::{Definition, Invocation, OPTIONAL_PLAYER};
use crate::bridge::bold::bold;
use crate::bridge::gains::Count;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};
use crate::bridge::{Action, Core};

pub const CATACOMBS: Definition = Definition {
    arguments: &[
        OPTIONAL_PLAYER,
        word("class or floor", "One class or floor, such as mage or m7"),
    ],
    ..lookup(
        "catacombs",
        &[
            "cata",
            "dungeons",
            "dungeon",
            "catacomb",
            "ca",
            "classaverage",
            "secrets",
        ],
        "Catacombs",
        "Show a player's Catacombs level, one class level, or the runs of one floor",
        catacombs,
    )
};

// The total experience for each Catacombs and class level. Hypixel's API has no such
// table, so it comes from the SkyBlock wiki.
const DUNGEON_XP: [u64; 50] = [
    50, 125, 235, 395, 625, 955, 1425, 2095, 3045, 4385, 6275, 8940, 12700, 17960, 25340, 35640,
    50040, 70040, 97640, 135640, 188140, 259640, 356640, 488640, 668640, 911640, 1239640, 1684640,
    2284640, 3084640, 4149640, 5559640, 7459640, 9959640, 13259640, 17559640, 23159640, 30359640,
    39559640, 51559640, 66559640, 85559640, 109559640, 139559640, 177559640, 225559640, 285559640,
    360559640, 453559640, 569809640,
];

// The experience for each level past 50, which is cosmetic, from the wiki page Dungeoneering.
const XP_ABOVE: u64 = 200_000_000;

const CLASSES: [&str; 5] = ["Healer", "Mage", "Berserk", "Archer", "Tank"];

fn catacombs(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    if let Some(floor) = pick(&invocation, &FLOORS, |floor| *floor) {
        return core.start_lookup(floor_lookup(floor.to_string()), invocation, now);
    }
    let class = pick(&invocation, &CLASSES, |c| *c).copied();
    let lookup = Lookup::with_gains(
        &CATACOMBS,
        move |member| [shown_total(member, class)],
        move |profile, [total]| catacombs_answer(profile, class, total),
    );
    core.start_lookup(lookup, invocation, now)
}

pub(super) fn catacombs_level(member: &Value) -> usize {
    level_of(catacombs_xp(member), &DUNGEON_XP)
}

fn catacombs_xp(member: &Value) -> u64 {
    found_xp(member).unwrap_or(0)
}

fn found_xp(member: &Value) -> Option<u64> {
    amount(&member["dungeons"]["dungeon_types"]["catacombs"]["experience"])
}

// The level that !catacombs shows. None for a profile without Catacombs experience.
pub(super) fn shown_catacombs_level(member: &Value) -> Option<String> {
    found_xp(member).map(exact_level)
}

fn level_with_overflow(experience: u64) -> usize {
    let above = experience.saturating_sub(DUNGEON_XP[DUNGEON_XP.len() - 1]) / XP_ABOVE;
    level_of(experience, &DUNGEON_XP) + above as usize
}

// With one decimal, which is cut and not rounded, so that a level shows only once the player has it.
fn exact_level(experience: u64) -> String {
    let level = level_with_overflow(experience);
    let above = level.saturating_sub(DUNGEON_XP.len()) as u64;
    let start = match level.min(DUNGEON_XP.len()).checked_sub(1) {
        Some(last) => DUNGEON_XP[last] + above * XP_ABOVE,
        None => 0,
    };
    let step = DUNGEON_XP.get(level).map_or(XP_ABOVE, |next| next - start);
    format!("{level}.{}", (experience - start) * 10 / step)
}

// Hypixel's own total can be far below the sum of the floors.
fn completed_runs(dungeons: &Value) -> u64 {
    (["catacombs", "master_catacombs"].iter())
        .filter_map(|kind| dungeons["dungeon_types"][kind]["tier_completions"].as_object())
        .flatten()
        .filter(|(floor, _)| *floor != "total")
        .map(|(_, runs)| experience(runs))
        .sum()
}

fn class_xp<'a>(dungeons: &'a Value, class: &str) -> &'a Value {
    &dungeons["player_classes"][class.to_lowercase()]["experience"]
}

// The experience of the class, or the secrets without one.
fn shown_total(member: &Value, class: Option<&str>) -> Option<u64> {
    let dungeons = &member["dungeons"];
    let Some(class) = class else {
        return amount(&dungeons["secrets"]);
    };
    let xp = || experience(class_xp(dungeons, class));
    dungeons["player_classes"].is_object().then(xp)
}

pub(super) fn class_levels(member: &Value) -> Levels {
    CLASSES
        .iter()
        .map(|class| {
            let xp = experience(class_xp(&member["dungeons"], class));
            (*class, level_with_overflow(xp))
        })
        .collect()
}

fn catacombs_answer(profile: &MemberProfile, class: Option<&str>, total: Count) -> Answer {
    let dungeons = &profile.member["dungeons"];
    if let Some(class) = class {
        let xp = total;
        let level = level_with_overflow(xp.number);
        if level > DUNGEON_XP.len() {
            let overflow = xp.number - DUNGEON_XP[DUNGEON_XP.len() - 1];
            let label = "Overflow XP".into();
            return pridge_level(class, profile, level.to_string(), xp, label, overflow);
        }
        return level_answer(class, profile, xp, &DUNGEON_XP);
    }
    let catacombs_xp = catacombs_xp(&profile.member);
    let catacombs = level_with_overflow(catacombs_xp);
    let levels = class_levels(&profile.member);
    let average = average_level(&levels);
    let mut found = String::new();
    if dungeons["secrets"].is_number() {
        let secrets = total.number;
        let noun = if secrets == 1 { "secret" } else { "secrets" };
        let runs = completed_runs(dungeons);
        let rate = if runs > 0 {
            format!(" ({:.1} per run)", secrets as f64 / runs as f64)
        } else {
            String::new()
        };
        found = format!("{total} {noun}{rate}, ");
    }
    let above = (levels.iter().map(|(_, level)| *level)).any(|level| level > DUNGEON_XP.len());
    let overflow = if above || catacombs > DUNGEON_XP.len() {
        " (counting overflow)"
    } else {
        ""
    };
    Ok(format!(
        "{} ({}) Catacombs {}, {found}class average {average:.1}, {}{overflow}",
        bold(&profile.player),
        profile.profile,
        bold(exact_level(catacombs_xp)),
        level_list(&levels),
    ))
}
