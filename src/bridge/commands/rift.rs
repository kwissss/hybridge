use serde_json::Value;

use super::Definition;
use super::profile_lookups::lookup;
use super::skyblock::{Answer, experience};
use crate::bridge::answer_style::shortened;
use crate::bridge::bold::bold;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};

pub const RIFT: Definition = Definition {
    other_names: &["motes", "timecharms"],
    ..lookup(
        "rift",
        &[],
        "Rift",
        "Show a player's Timecharms, Enigma Souls, and Motes",
        |core, invocation, now| {
            core.start_lookup(Lookup::line(&RIFT, rift_answer), invocation, now)
        },
    )
};

// From the wiki pages Timecharms and Enigma Soul.
const TIMECHARMS: usize = 8;
const ENIGMA_SOULS: usize = 52;

fn rift_answer(profile: &MemberProfile) -> Answer {
    let (player, name) = (&profile.player, &profile.profile);
    let rift = &profile.member["rift"];
    let length = |list: &Value| list.as_array().map_or(0, Vec::len);
    let timecharms = length(&rift["gallery"]["secured_trophies"]);
    let souls = length(&rift["enigma"]["found_souls"]);
    let motes = experience(&profile.member["player_stats"]["rift"]["lifetime_motes_earned"]);
    if timecharms == 0 && souls == 0 && motes == 0 {
        return Ok(format!("No Rift progress found for {player} ({name})."));
    }
    Ok(format!(
        "{} ({name}) has {} of {TIMECHARMS} Timecharms, {} of {ENIGMA_SOULS} Enigma Souls, and earned {} Motes in all.",
        bold(player),
        bold(timecharms),
        bold(souls),
        bold(shortened(motes)),
    ))
}
