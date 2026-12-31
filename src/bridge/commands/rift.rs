use serde_json::Value;

use super::Definition;
use super::profile_lookups::lookup;
use super::skyblock::{Answer, amount};
use crate::bridge::bold::bold;
use crate::bridge::gains::Count;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};

pub const RIFT: Definition = Definition {
    other_names: &["motes", "timecharms"],
    ..lookup(
        "rift",
        &[],
        "Rift",
        "Show a player's Timecharms, Enigma Souls, and Motes",
        |core, invocation, now| {
            let lookup = Lookup::with_gains(&RIFT, rift_numbers, rift_answer);
            core.start_lookup(lookup, invocation, now)
        },
    )
};

// From the wiki pages Timecharms and Enigma Soul.
const TIMECHARMS: usize = 8;
const ENIGMA_SOULS: usize = 52;

fn rift_numbers(member: &Value) -> [Option<u64>; 1] {
    [amount(
        &member["player_stats"]["rift"]["lifetime_motes_earned"],
    )]
}

fn rift_answer(profile: &MemberProfile, [motes]: [Count; 1]) -> Answer {
    let (player, name) = (&profile.player, &profile.profile);
    let rift = &profile.member["rift"];
    let length = |list: &Value| list.as_array().map_or(0, Vec::len);
    let timecharms = length(&rift["gallery"]["secured_trophies"]);
    let souls = length(&rift["enigma"]["found_souls"]);
    if timecharms == 0 && souls == 0 && motes.number == 0 {
        return Ok(format!("No Rift progress found for {player} ({name})."));
    }
    Ok(format!(
        "{} ({name}) has {} of {TIMECHARMS} Timecharms, {} of {ENIGMA_SOULS} Enigma Souls, and earned {} Motes in all.",
        bold(player),
        bold(timecharms),
        bold(souls),
        motes.bold_short(),
    ))
}
