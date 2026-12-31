use serde_json::Value;

use super::Definition;
use super::profile_lookups::lookup;
use super::skyblock::{Answer, amount, experience};
use crate::bridge::answer_style::noun;
use crate::bridge::bold::bold;
use crate::bridge::gains::Count;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};

pub const FISHING: Definition = lookup(
    "fishing",
    &["fish"],
    "Fishing",
    "Show what a player fished",
    |core, invocation, now| {
        let lookup = Lookup::with_gains(&FISHING, fishing_numbers, fishing_answer);
        core.start_lookup(lookup, invocation, now)
    },
);

fn fishing_numbers(member: &Value) -> [Option<u64>; 1] {
    [amount(&member["player_stats"]["items_fished"]["total"])]
}

fn fishing_answer(profile: &MemberProfile, [total]: [Count; 1]) -> Answer {
    let (player, name) = (&profile.player, &profile.profile);
    let stats = &profile.member["player_stats"];
    let fished = &stats["items_fished"];
    // player_stats has sea_creature_kills too, but it does not match the bestiary.
    let sea_creatures = &stats["pets"]["milestone"]["sea_creatures_killed"];
    let count = |value| Count::without_gain(experience(value));
    let parts: Vec<String> = [
        (total, "catch", "catches"),
        (count(sea_creatures), "sea creature", "sea creatures"),
        (count(&fished["treasure"]), "good catch", "good catches"),
        (
            count(&fished["large_treasure"]),
            "great catch",
            "great catches",
        ),
        (
            count(&fished["outstanding"]),
            "outstanding catch",
            "outstanding catches",
        ),
        (count(&fished["trophy_frog"]), "trophy frog", "trophy frogs"),
    ]
    .into_iter()
    .filter(|(count, ..)| count.number > 0)
    .map(|(count, one, many)| format!("{} {}", count.bold(), noun(count.number, one, many)))
    .collect();
    if parts.is_empty() {
        return Ok(format!("No catches found for {player} ({name})."));
    }
    Ok(format!("{} ({name}) {}", bold(player), parts.join(", ")))
}
