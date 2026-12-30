use std::collections::HashSet;

use serde_json::Value;

use super::Definition;
use super::profile_lookups::lookup;
use super::skyblock::{Answer, level_of};
use crate::bridge::answer_style::{noun, thousands};
use crate::bridge::bold::bold;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};

pub const MINIONS: Definition = lookup(
    "minions",
    &["minion"],
    "Minions",
    "Show the unique minions of a player's co-op",
    |core, invocation, now| {
        core.start_lookup(Lookup::line(&MINIONS, minions_answer), invocation, now)
    },
);

// The slots of a new island, and the unique minions for each further one, from the wiki page Minions.
const FIRST_SLOTS: u64 = 5;
const SLOT_CRAFTS: [u64; 22] = [
    5, 15, 30, 50, 75, 100, 125, 150, 175, 200, 225, 250, 275, 300, 350, 400, 450, 500, 550, 600,
    650, 700,
];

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
    let minions = noun(count, "minion", "minions");
    let mut line = format!(
        "{} ({name}) {} unique {minions}",
        bold(player),
        bold(thousands(count))
    );
    let bought = profile.bought_minion_slots;
    let slots = FIRST_SLOTS + level_of(count, &SLOT_CRAFTS) as u64 + bought;
    line.push_str(&format!(", {} minion slots", bold(thousands(slots))));
    if bought > 0 {
        line.push_str(&format!(" ({} bought)", thousands(bought)));
    }
    if let Some(next) = SLOT_CRAFTS.iter().find(|crafts| **crafts > count) {
        line.push_str(&format!(", next slot at {next}"));
    }
    Ok(line)
}
