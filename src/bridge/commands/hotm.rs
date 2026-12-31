use serde_json::Value;

use super::Definition;
use super::profile_lookups::lookup;
use super::skyblock::{Answer, amount, experience, level_of};
use crate::bridge::bold::bold;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};
use crate::bridge::skill_tree::{self, level_text};
use crate::bridge::{item_names, mining_tree};

pub const HOTM: Definition = Definition {
    other_names: &["mining"],
    ..lookup(
        "hotm",
        &[],
        "Heart of the Mountain",
        "Show a player's HotM level",
        |core, invocation, now| {
            core.start_lookup(Lookup::line(&HOTM, hotm_answer), invocation, now)
        },
    )
};

// The total experience for each level.
const TOTALS: [u64; 10] = [
    0, 3_000, 12_000, 37_000, 97_000, 197_000, 347_000, 557_000, 847_000, 1_247_000,
];

fn hotm_experience(member: &Value) -> Option<u64> {
    amount(&member["skill_tree"]["experience"]["mining"])
        .or_else(|| amount(&member["mining_core"]["experience"]))
}

pub(super) fn hotm_level(member: &Value) -> Option<usize> {
    hotm_experience(member).map(|found| level_of(found, &TOTALS))
}

fn hotm_answer(profile: &MemberProfile) -> Answer {
    let (player, name) = (&profile.player, &profile.profile);
    let tree = &profile.member["skill_tree"];
    let old = &profile.member["mining_core"];
    let Some(found) = hotm_experience(&profile.member) else {
        return Ok(format!("No HotM experience found for {player} ({name})."));
    };
    let level = level_text("HotM", found, &TOTALS);
    let mut line = format!("{} ({name}) {level}", bold(player));
    let slot = skill_tree::slot(&profile.member, "mining");
    let core = if mining_tree::is_old(&profile.member) {
        &old["nodes"]["special_0"]
    } else {
        &skill_tree::perks(&profile.member, "mining")["core_of_the_mountain"]
    };
    let core = experience(core);
    if core > 0 {
        line.push_str(&format!(", Core of the Mountain {core}"));
    }
    let ability = tree["selected_ability"][&slot].as_str();
    if let Some(ability) = ability.and_then(item_names::from_id) {
        line.push_str(&format!(", {ability}"));
    }
    Ok(line)
}
