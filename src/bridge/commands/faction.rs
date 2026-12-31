use serde_json::Value;

use super::Definition;
use super::profile_lookups::lookup;
use super::skyblock::Answer;
use crate::bridge::answer_style::thousands;
use crate::bridge::bold::bold;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};

pub const FACTION: Definition = Definition {
    other_names: &["factions", "reputation"],
    ..lookup(
        "faction",
        &["rep"],
        "Faction",
        "Show a player's faction on the Crimson Isle",
        |core, invocation, now| {
            core.start_lookup(Lookup::line(&FACTION, faction_answer), invocation, now)
        },
    )
};

fn faction_answer(profile: &MemberProfile) -> Answer {
    let (player, name) = (&profile.player, &profile.profile);
    let data = &profile.member["nether_island_player_data"];
    let faction = match data["selected_faction"].as_str() {
        Some("mages") => "Mages",
        Some("barbarians") => "Barbarians",
        _ => return Ok(format!("{player} ({name}) has joined no faction.")),
    };
    Ok(format!(
        "{} ({name}) is with the {}, Mage reputation {}, Barbarian reputation {}.",
        bold(player),
        bold(faction),
        bold(reputation(&data["mages_reputation"])),
        bold(reputation(&data["barbarians_reputation"])),
    ))
}

fn reputation(value: &Value) -> String {
    let whole = value.as_f64().unwrap_or(0.0) as i64;
    let sign = if whole < 0 { "-" } else { "" };
    format!("{sign}{}", thousands(whole.unsigned_abs()))
}
