use std::time::Instant;

use super::skyblock::{
    Answer, Levels, api_off, average_level, choice, experience, level_answer, level_list, level_of,
    names, pick,
};
use super::{CORRECTION_COOLDOWN, Category, Definition, Invocation, Level, OPTIONAL_PLAYER, Run};
use crate::bridge::bold::bold;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};
use crate::bridge::{Action, Core};

pub const SKILLS: Definition = Definition {
    name: "skills",
    aliases: &["skill", "sa"],
    title: "Skills",
    description: "Show a player's skill average, or one skill",
    category: Some(Category::SkyBlock),
    game_help: None,
    level: Level::Everyone,
    cooldown: CORRECTION_COOLDOWN,
    arguments: &[
        OPTIONAL_PLAYER,
        choice("skill", "One skill, such as farming", &SKILL_NAMES),
    ],
    run: Run::Chat(skills),
    limit: None,
    approval: None,
    link_hint: false,
    always_in_game: false,
    grantable: false,
    prefix_names: &[],
    second_words: &[],
    switch: None,
};

const SKILL_NAMES: [&str; SKILL_LIST.len()] = names!(SKILL_LIST);

struct Skill {
    name: &'static str,
    max_level: usize,
    // The levels above max_level that the member unlocked.
    unlocked: fn(&serde_json::Value) -> usize,
}

// The skills of the skill average, in the order of Hypixel's skills resource. The
// cosmetic skills, Runecrafting and Social, do not count.
const SKILL_LIST: [Skill; 10] = [
    // Farming above 50 needs the Jacob's contest perk, one level for each upgrade.
    capped("Farming", 50, |member| {
        level_count(&member["jacobs_contest"]["perks"]["farming_level_cap"])
    }),
    skill("Mining", 60),
    skill("Combat", 60),
    // Foraging counts up to its highest cap, 57, for every player, because the
    // profile does not show every unlock above 50 reliably.
    skill("Foraging", 57),
    skill("Fishing", 50),
    skill("Enchanting", 60),
    skill("Alchemy", 50),
    skill("Carpentry", 50),
    // Taming above 50 needs one pet type sacrificed for each level.
    capped("Taming", 50, |member| {
        member["pets_data"]["pet_care"]["pet_types_sacrificed"]
            .as_array()
            .map_or(0, Vec::len)
    }),
    skill("Hunting", 50),
];

fn level_count(value: &serde_json::Value) -> usize {
    value.as_u64().unwrap_or(0) as usize
}

const fn skill(name: &'static str, max_level: usize) -> Skill {
    capped(name, max_level, |_| 0)
}

const fn capped(
    name: &'static str,
    max_level: usize,
    unlocked: fn(&serde_json::Value) -> usize,
) -> Skill {
    Skill {
        name,
        max_level,
        unlocked,
    }
}

// The total experience for each level, from Hypixel's /v2/resources/skyblock/skills.
// Every skill above shares this table up to its highest level.
const SKILL_XP: [u64; 60] = [
    50, 175, 375, 675, 1175, 1925, 2925, 4425, 6425, 9925, 14925, 22425, 32425, 47425, 67425,
    97425, 147425, 222425, 322425, 522425, 822425, 1222425, 1722425, 2322425, 3022425, 3822425,
    4722425, 5722425, 6822425, 8022425, 9322425, 10722425, 12222425, 13822425, 15522425, 17322425,
    19222425, 21222425, 23322425, 25522425, 27822425, 30222425, 32722425, 35322425, 38072425,
    40972425, 44072425, 47472425, 51172425, 55172425, 59472425, 64072425, 68972425, 74172425,
    79672425, 85472425, 91572425, 97972425, 104672425, 111672425,
];

fn skills(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let skill = pick(&invocation, &SKILL_LIST, |s| s.name);
    let lookup = Lookup::line(&SKILLS, move |profile| skills_answer(profile, skill));
    core.start_lookup(lookup, invocation, now)
}

// None while the player turned the Skills API off: the profile then has no skill experience at all.
pub(super) fn skill_experience(member: &serde_json::Value) -> Option<&serde_json::Value> {
    Some(&member["player_data"]["experience"]).filter(|all| all.is_object())
}

fn skill_xp(all: &serde_json::Value, skill: &Skill) -> u64 {
    experience(&all[format!("SKILL_{}", skill.name.to_uppercase())])
}

fn skill_totals(member: &serde_json::Value, skill: &Skill) -> &'static [u64] {
    let cap = skill.max_level + (skill.unlocked)(member);
    &SKILL_XP[..cap.min(SKILL_XP.len())]
}

pub(super) fn skill_levels(member: &serde_json::Value, all: &serde_json::Value) -> Levels {
    SKILL_LIST
        .iter()
        .map(|skill| {
            let level = level_of(skill_xp(all, skill), skill_totals(member, skill));
            (skill.name, level)
        })
        .collect()
}

fn skills_answer(profile: &MemberProfile, skill: Option<&Skill>) -> Answer {
    let member = &profile.member;
    let Some(all) = skill_experience(member) else {
        return Err(api_off("Skills", &profile.player, &profile.profile));
    };
    if let Some(skill) = skill {
        let totals = skill_totals(member, skill);
        return level_answer(skill.name, profile, skill_xp(all, skill), totals);
    }
    let levels = skill_levels(member, all);
    let average = average_level(&levels);
    Ok(format!(
        "{} ({}) skill average {}, {}",
        bold(&profile.player),
        profile.profile,
        bold(format!("{average:.1}")),
        level_list(&levels),
    ))
}
