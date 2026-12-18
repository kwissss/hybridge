use std::time::{Duration, Instant};

use super::skyblock::{Answer, experience, pridge_level};
use super::{Definition, Invocation, Level, PLAYER, Run};
use crate::bridge::answer_style::thousands;
use crate::bridge::lookup_answers::Lookup;
use crate::bridge::lookups::MemberProfile;
use crate::bridge::{Action, Core};

pub const LEVEL: Definition = Definition {
    name: "level",
    aliases: &["lvl"],
    title: "SkyBlock Level",
    description: "Show a player's SkyBlock level",
    level: Level::Everyone,
    cooldown: Duration::from_secs(10),
    arguments: &[PLAYER],
    run: Run::Answer(level),
};

pub(super) const COMMANDS: &[Definition] = &[LEVEL];

fn level(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let player = invocation.arguments.first().cloned();
    core.start_lookup(
        Lookup::Level,
        player,
        invocation.caller,
        invocation.requester,
        now,
    )
}

// SkyBlock levels each need 100 experience.
const XP_PER_LEVEL: u64 = 100;

fn skyblock_experience(profile: &MemberProfile) -> u64 {
    experience(&profile.member["leveling"]["experience"])
}

pub fn skyblock_level(profile: &MemberProfile) -> u64 {
    skyblock_experience(profile) / XP_PER_LEVEL
}

pub fn level_answer(profile: &MemberProfile) -> Answer {
    let experience = skyblock_experience(profile);
    let level = experience / XP_PER_LEVEL;
    let label = format!("XP for level {}", thousands(level + 1));
    let rest = XP_PER_LEVEL - experience % XP_PER_LEVEL;
    pridge_level("SkyBlock", profile, level, experience, label, rest)
}
