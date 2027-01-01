use serde_json::Value;

use super::Definition;
use super::profile_lookups::lookup;
use super::skyblock::{Answer, experience};
use crate::bridge::answer_style::{noun, thousands};
use crate::bridge::bold::bold;
use crate::bridge::gains::Count;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};

pub const NUCLEUS: Definition = lookup(
    "nucleus",
    &["nuc"],
    "Crystal Nucleus",
    "Show a player's Crystal Nucleus runs and Mines of Divan treasures",
    |core, invocation, now| {
        let lookup = Lookup::with_gains(&NUCLEUS, nucleus_numbers, nucleus_answer)
            .with_achievements(|found| found.divan_treasures > 0);
        core.start_lookup(lookup, invocation, now)
    },
);

// Each run places all of these. Hypixel's own count of the runs stops at 50.
const CRYSTALS: [&str; 5] = [
    "jade_crystal",
    "amber_crystal",
    "amethyst_crystal",
    "sapphire_crystal",
    "topaz_crystal",
];

fn nucleus_numbers(member: &Value) -> [Option<u64>; 1] {
    let crystals = &member["mining_core"]["crystals"];
    let placed = CRYSTALS.map(|crystal| experience(&crystals[crystal]["total_placed"]));
    let runs = placed.into_iter().fold(u64::MAX, u64::min);
    [crystals.is_object().then_some(runs)]
}

fn nucleus_answer(profile: &MemberProfile, [runs]: [Count; 1]) -> Answer {
    let (player, name) = (&profile.player, &profile.profile);
    let treasures = (profile.achievements).map_or(0, |found| found.divan_treasures);
    if runs.number == 0 && treasures == 0 {
        return Ok(format!(
            "No Crystal Nucleus runs found for {player} ({name})."
        ));
    }
    let mut line = format!(
        "{} ({name}) {} Crystal Nucleus {}",
        bold(player),
        runs.bold(),
        noun(runs.number, "run", "runs")
    );
    if treasures > 0 {
        let treasures_noun = noun(treasures, "treasure", "treasures");
        line.push_str(&format!(
            ", {} Mines of Divan {treasures_noun} on all profiles",
            bold(thousands(treasures))
        ));
    }
    Ok(line)
}
