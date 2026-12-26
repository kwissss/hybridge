use std::time::Instant;

use serde_json::Value;

use super::skyblock::{Answer, experience, pridge_level};
use super::{CORRECTION_COOLDOWN, Category, Definition, Invocation, Level, OPTIONAL_PLAYER, Run};
use crate::bridge::answer_style::thousands;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};
use crate::bridge::{Action, Core};

pub const LEVEL: Definition = Definition {
    name: "level",
    aliases: &["lvl"],
    title: "SkyBlock Level",
    description: "Show a player's SkyBlock level",
    category: Some(Category::SkyBlock),
    game_help: None,
    level: Level::Everyone,
    cooldown: CORRECTION_COOLDOWN,
    arguments: &[OPTIONAL_PLAYER],
    run: Run::Answer(level),
    limit: None,
    approval: None,
    link_hint: false,
    always_in_game: false,
    grantable: false,
    prefix_names: &[],
    second_words: &[],
    switch: None,
};

pub(super) const COMMANDS: &[Definition] = &[LEVEL];

fn level(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    core.start_lookup(Lookup::Level, invocation, now)
}

// SkyBlock levels each need 100 experience.
const XP_PER_LEVEL: u64 = 100;

fn skyblock_experience(member: &Value) -> u64 {
    experience(&member["leveling"]["experience"])
}

// From the member's object in Hypixel's profile.
pub fn skyblock_level(member: &Value) -> u64 {
    skyblock_experience(member) / XP_PER_LEVEL
}

pub fn level_answer(profile: &MemberProfile) -> Answer {
    let experience = skyblock_experience(&profile.member);
    let level = experience / XP_PER_LEVEL;
    let label = format!("XP for level {}", thousands(level + 1));
    let rest = XP_PER_LEVEL - experience % XP_PER_LEVEL;
    pridge_level("SkyBlock", profile, level, experience, label, rest)
}
