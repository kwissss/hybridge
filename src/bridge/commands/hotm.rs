use super::Definition;
use super::profile_lookups::lookup;
use super::skyblock::{Answer, experience, level_of};
use crate::bridge::answer_style::thousands;
use crate::bridge::bold::bold;
use crate::bridge::item_names;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};
use crate::bridge::mining_tree;

pub const HOTM: Definition = lookup(
    "hotm",
    &[],
    "Heart of the Mountain",
    "Show a player's HotM level",
    |core, invocation, now| core.start_lookup(Lookup::line(&HOTM, hotm_answer), invocation, now),
);

// The total experience for each level.
const TOTALS: [u64; 10] = [
    0, 3_000, 12_000, 37_000, 97_000, 197_000, 347_000, 557_000, 847_000, 1_247_000,
];

fn hotm_answer(profile: &MemberProfile) -> Answer {
    let (player, name) = (&profile.player, &profile.profile);
    let tree = &profile.member["skill_tree"];
    let old = &profile.member["mining_core"];
    let Some(found) = [&tree["experience"]["mining"], &old["experience"]]
        .into_iter()
        .find(|value| value.is_number())
    else {
        return Ok(format!("No HotM experience found for {player} ({name})."));
    };
    let total = experience(found);
    let level = level_of(total, &TOTALS);
    let mut line = format!("{} ({name}) HotM {}", bold(player), bold(level));
    if let Some(next) = TOTALS.get(level) {
        let left = thousands(next - total);
        line.push_str(&format!(", {left} XP to level {}", level + 1));
    }
    let slot = mining_tree::slot(&profile.member);
    let core = if mining_tree::is_old(&profile.member) {
        &old["nodes"]["special_0"]
    } else {
        &mining_tree::perks(&profile.member)["core_of_the_mountain"]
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
