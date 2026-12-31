use std::cmp::Reverse;

use super::Definition;
use super::profile_lookups::lookup;
use super::skyblock::{Answer, experience};
use crate::bridge::answer_style::{noun, thousands};
use crate::bridge::bold::bold;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};

pub const SAFARI: Definition = Definition {
    other_names: &["critter", "critters"],
    ..lookup(
        "safari",
        &[],
        "Critter Safari",
        "Show the critters that a player caught",
        |core, invocation, now| {
            core.start_lookup(Lookup::line(&SAFARI, safari_answer), invocation, now)
        },
    )
};

// The critters of the Critterdex, from the wiki page Critter Safari.
const CRITTERDEX: usize = 37;

const BIOMES: [&str; 4] = ["Cavern", "Forest", "Icy", "Haunted"];

fn safari_answer(profile: &MemberProfile) -> Answer {
    let (player, name) = (&profile.player, &profile.profile);
    let safari = &profile.member["safari"];
    let captures = &safari["biome_captures"];
    let mut biomes = BIOMES.map(|biome| (biome, experience(&captures[biome.to_lowercase()])));
    let total: u64 = biomes.iter().map(|(_, count)| count).sum();
    if total == 0 {
        return Ok(format!("No critters found for {player} ({name})."));
    }
    biomes.sort_by_key(|(_, count)| Reverse(*count));
    let critters = noun(total, "critter", "critters");
    let biomes = biomes.map(|(biome, count)| format!("{biome} {}", thousands(count)));
    let critterdex = (safari["discovered_critters"].as_array())
        .map(|found| format!(", Critterdex {} of {CRITTERDEX}", found.len()))
        .unwrap_or_default();
    let mut line = format!(
        "{} ({name}) {} {critters}{critterdex}, {}",
        bold(player),
        bold(thousands(total)),
        biomes.join(", ")
    );
    let sparkling = experience(&safari["total_captured_sparkling_critters"]);
    if sparkling > 0 {
        line.push_str(&format!(", {} sparkling", bold(thousands(sparkling))));
    }
    Ok(line)
}
