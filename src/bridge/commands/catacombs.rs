use std::time::Instant;

use super::profile_lookups::lookup;
use super::skyblock::{
    Answer, Levels, average_level, choice, experience, level_answer, level_list, level_of, pick,
    pridge_level,
};
use super::{Definition, Invocation, OPTIONAL_PLAYER};
use crate::bridge::answer_style::thousands;
use crate::bridge::bold::bold;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};
use crate::bridge::{Action, Core};

pub const CATACOMBS: Definition = Definition {
    arguments: &[
        OPTIONAL_PLAYER,
        choice("class", "One class, such as mage", &CLASSES),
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
        "Show a player's Catacombs level, or one class level",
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
    let class = pick(&invocation, &CLASSES, |c| *c);
    let lookup = Lookup::line(&CATACOMBS, move |profile| {
        catacombs_answer(profile, class.copied())
    });
    core.start_lookup(lookup, invocation, now)
}

pub(super) fn catacombs_level(member: &serde_json::Value) -> usize {
    let catacombs = &member["dungeons"]["dungeon_types"]["catacombs"];
    level_of(experience(&catacombs["experience"]), &DUNGEON_XP)
}

fn level_with_overflow(experience: u64) -> usize {
    let above = experience.saturating_sub(DUNGEON_XP[DUNGEON_XP.len() - 1]) / XP_ABOVE;
    level_of(experience, &DUNGEON_XP) + above as usize
}

// Hypixel's own total can be far below the sum of the floors.
fn completed_runs(dungeons: &serde_json::Value) -> u64 {
    (["catacombs", "master_catacombs"].iter())
        .filter_map(|kind| dungeons["dungeon_types"][kind]["tier_completions"].as_object())
        .flatten()
        .filter(|(floor, _)| *floor != "total")
        .map(|(_, runs)| experience(runs))
        .sum()
}

fn catacombs_answer(profile: &MemberProfile, class: Option<&str>) -> Answer {
    let dungeons = &profile.member["dungeons"];
    let class_xp =
        |class: &str| experience(&dungeons["player_classes"][class.to_lowercase()]["experience"]);
    if let Some(class) = class {
        let xp = class_xp(class);
        let level = level_with_overflow(xp);
        if level > DUNGEON_XP.len() {
            let overflow = xp - DUNGEON_XP[DUNGEON_XP.len() - 1];
            let label = "Overflow XP".into();
            return pridge_level(class, profile, level.to_string(), xp, label, overflow);
        }
        return level_answer(class, profile, xp, &DUNGEON_XP);
    }
    let xp = experience(&dungeons["dungeon_types"]["catacombs"]["experience"]);
    let catacombs = level_with_overflow(xp);
    let levels: Levels = CLASSES
        .iter()
        .map(|class| (*class, level_with_overflow(class_xp(class))))
        .collect();
    let average = average_level(&levels);
    let mut found = String::new();
    if dungeons["secrets"].is_number() {
        let secrets = experience(&dungeons["secrets"]);
        let noun = if secrets == 1 { "secret" } else { "secrets" };
        let runs = completed_runs(dungeons);
        let rate = if runs > 0 {
            format!(" ({:.1} per run)", secrets as f64 / runs as f64)
        } else {
            String::new()
        };
        found = format!("{} {noun}{rate}, ", thousands(secrets));
    }
    let above = (levels.iter().map(|(_, level)| *level)).any(|level| level > DUNGEON_XP.len());
    let overflow = if above || catacombs > DUNGEON_XP.len() {
        ", counting overflow"
    } else {
        ""
    };
    Ok(format!(
        "{} ({}) Catacombs {}, {found}class average {average:.1}, {}{overflow}",
        bold(&profile.player),
        profile.profile,
        bold(catacombs),
        level_list(&levels),
    ))
}
