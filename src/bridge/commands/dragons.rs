use serde_json::Value;

use super::Definition;
use super::profile_lookups::lookup;
use super::skyblock::{Answer, amount, experience};
use crate::bridge::answer_style::{noun, shortened};
use crate::bridge::bold::bold;
use crate::bridge::gains::Count;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};

pub const DRAGONS: Definition = lookup(
    "dragons",
    &["dragon"],
    "Dragons",
    "Show a player's Summoning Eyes and most damage to a dragon",
    |core, invocation, now| {
        let lookup = Lookup::with_gains(&DRAGONS, dragons_numbers, dragons_answer);
        core.start_lookup(lookup, invocation, now)
    },
);

fn fights(member: &Value) -> &Value {
    &member["player_stats"]["end_island"]["dragon_fight"]
}

fn dragons_numbers(member: &Value) -> [Option<u64>; 2] {
    let fights = fights(member);
    [
        amount(&fights["summoning_eyes_contributed"]["total"]),
        amount(&fights["amount_summoned"]["total"]),
    ]
}

fn dragons_answer(profile: &MemberProfile, [eyes, dragons]: [Count; 2]) -> Answer {
    let (player, name) = (&profile.player, &profile.profile);
    let damage = experience(&fights(&profile.member)["most_damage"]["best"]);
    if eyes.number == 0 && damage == 0 {
        return Ok(format!("No dragon fights found for {player} ({name})."));
    }
    let mut line = format!(
        "{} ({name}) placed {} {} for {} {}",
        bold(player),
        eyes.bold(),
        noun(eyes.number, "Summoning Eye", "Summoning Eyes"),
        dragons.bold(),
        noun(dragons.number, "dragon", "dragons"),
    );
    if damage > 0 {
        line.push_str(&format!(", most damage to one {}", bold(shortened(damage))));
    }
    Ok(format!("{line}."))
}
