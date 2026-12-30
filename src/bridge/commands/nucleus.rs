use super::Definition;
use super::profile_lookups::lookup;
use super::skyblock::{Answer, experience};
use crate::bridge::answer_style::thousands;
use crate::bridge::bold::bold;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};

pub const NUCLEUS: Definition = lookup(
    "nucleus",
    &["nuc"],
    "Crystal Nucleus",
    "Show a player's Crystal Nucleus runs",
    |core, invocation, now| {
        core.start_lookup(Lookup::line(&NUCLEUS, nucleus_answer), invocation, now)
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

fn nucleus_answer(profile: &MemberProfile) -> Answer {
    let (player, name) = (&profile.player, &profile.profile);
    let crystals = &profile.member["mining_core"]["crystals"];
    let placed = CRYSTALS.map(|crystal| experience(&crystals[crystal]["total_placed"]));
    let runs = placed.into_iter().fold(u64::MAX, u64::min);
    if runs == 0 {
        return Ok(format!(
            "No Crystal Nucleus runs found for {player} ({name})."
        ));
    }
    let noun = if runs == 1 { "run" } else { "runs" };
    Ok(format!(
        "{} ({name}) {} Crystal Nucleus {noun}",
        bold(player),
        bold(thousands(runs))
    ))
}
