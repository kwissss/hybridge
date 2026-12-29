use std::collections::HashSet;

use serde_json::Value;

use super::Definition;
use super::profile_lookups::lookup;
use super::skyblock::Answer;
use crate::bridge::answer_style::thousands;
use crate::bridge::bold::bold;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};

pub const MINIONS: Definition = lookup(
    "minions",
    &[],
    "Minions",
    "Show the unique minions of a player's co-op",
    |core, invocation, now| {
        core.start_lookup(Lookup::line(&MINIONS, minions_answer), invocation, now)
    },
);

fn minions_answer(profile: &MemberProfile) -> Answer {
    let (player, name) = (&profile.player, &profile.profile);
    let own = &profile.member["player_data"]["crafted_generators"];
    let crafted: HashSet<&str> = std::iter::once(own)
        .chain(profile.others.iter().map(|other| &other.crafted_minions))
        .filter_map(Value::as_array)
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let count = crafted.len() as u64;
    if count == 0 {
        return Ok(format!("No minions found for {player} ({name})."));
    }
    let noun = if count == 1 { "minion" } else { "minions" };
    let mut line = format!(
        "{} ({name}) {} unique {noun}",
        bold(player),
        bold(thousands(count))
    );
    let slots = profile.bought_minion_slots;
    if slots > 0 {
        let noun = if slots == 1 { "slot" } else { "slots" };
        line.push_str(&format!(", {} bought {noun}", bold(thousands(slots))));
    }
    Ok(line)
}
