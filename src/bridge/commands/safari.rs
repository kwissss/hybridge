use std::cmp::Reverse;

use serde_json::Value;

use super::Definition;
use super::profile_lookups::lookup;
use super::skyblock::{Answer, amount, kinds};
use crate::bridge::answer_style::noun;
use crate::bridge::bold::bold;
use crate::bridge::gains::Count;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};

pub const SAFARI: Definition = Definition {
    other_names: &["critter", "critters"],
    ..lookup(
        "safari",
        &[],
        "Critter Safari",
        "Show the critters that a player caught",
        |core, invocation, now| {
            let lookup = Lookup::with_gains(&SAFARI, safari_numbers, safari_answer);
            core.start_lookup(lookup, invocation, now)
        },
    )
};

// The critters of the Critterdex, from the wiki page Critter Safari.
const CRITTERDEX: usize = 37;

const BIOMES: [&str; 4] = ["Cavern", "Forest", "Icy", "Haunted"];

// The sparkling critters come last.
fn safari_numbers(member: &Value) -> [Option<u64>; 5] {
    let safari = &member["safari"];
    let biomes = BIOMES.map(str::to_lowercase);
    let [cavern, forest, icy, haunted] = kinds(&safari["biome_captures"], biomes);
    let sparkling = amount(&safari["total_captured_sparkling_critters"]);
    [cavern, forest, icy, haunted, sparkling]
}

fn safari_answer(profile: &MemberProfile, counts: [Count; 5]) -> Answer {
    let [captures @ .., sparkling] = counts;
    let (player, name) = (&profile.player, &profile.profile);
    let safari = &profile.member["safari"];
    let total: Count = captures.into_iter().sum();
    if total.number == 0 {
        return Ok(format!("No critters found for {player} ({name})."));
    }
    let mut biomes: Vec<(&str, Count)> = BIOMES.into_iter().zip(captures).collect();
    biomes.sort_by_key(|(_, count)| Reverse(count.number));
    let critters = noun(total.number, "critter", "critters");
    let biomes: Vec<String> = (biomes.iter())
        .map(|(biome, count)| format!("{biome} {count}"))
        .collect();
    let critterdex = (safari["discovered_critters"].as_array())
        .map(|found| format!(", Critterdex {} of {CRITTERDEX}", found.len()))
        .unwrap_or_default();
    let mut line = format!(
        "{} ({name}) {} {critters}{critterdex}, {}",
        bold(player),
        total.bold(),
        biomes.join(", ")
    );
    if sparkling.number > 0 {
        line.push_str(&format!(", {} sparkling", sparkling.bold()));
    }
    Ok(line)
}
