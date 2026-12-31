use std::time::Instant;

use serde_json::Value;

use super::profile_lookups::lookup;
use super::skyblock::{Answer, amount, pridge_level};
use super::{Definition, Invocation};
use crate::bridge::answer_style::thousands;
use crate::bridge::gains::Count;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};
use crate::bridge::{Action, Core};

pub const LEVEL: Definition = lookup(
    "level",
    &["lvl", "sblvl", "sblevel", "skyblocklevel"],
    "SkyBlock Level",
    "Show a player's SkyBlock level",
    level,
);

fn level(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let lookup = Lookup::with_gains(&LEVEL, |member| [skyblock_experience(member)], level_answer);
    core.start_lookup(lookup, invocation, now)
}

// SkyBlock levels each need 100 experience.
const XP_PER_LEVEL: u64 = 100;

pub(super) fn skyblock_experience(member: &Value) -> Option<u64> {
    amount(&member["leveling"]["experience"])
}

// From the member's object in Hypixel's profile.
pub fn skyblock_level(member: &Value) -> u64 {
    skyblock_experience(member).unwrap_or(0) / XP_PER_LEVEL
}

fn level_answer(profile: &MemberProfile, [xp]: [Count; 1]) -> Answer {
    let level = xp.number / XP_PER_LEVEL;
    let label = format!("XP for level {}", thousands(level + 1));
    let rest = XP_PER_LEVEL - xp.number % XP_PER_LEVEL;
    pridge_level("SkyBlock", profile, thousands(level), xp, label, rest)
}
