use super::Definition;
use super::profile_lookups::lookup;
use super::skyblock::{Answer, experience};
use crate::bridge::answer_style::thousands;
use crate::bridge::bold::bold;
use crate::bridge::item_names;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};

pub const MAGICAL_POWER: Definition = lookup(
    "mp",
    &[],
    "Magical Power",
    "Show a player's Magical Power and the selected power",
    |core, invocation, now| {
        core.start_lookup(
            Lookup::line(&MAGICAL_POWER, magical_power_answer),
            invocation,
            now,
        )
    },
);

fn magical_power_answer(profile: &MemberProfile) -> Answer {
    let (player, name) = (&profile.player, &profile.profile);
    let storage = &profile.member["accessory_bag_storage"];
    // Hypixel gives the highest one that the player ever had, and not the current one.
    let magical_power = experience(&storage["highest_magical_power"]);
    if magical_power == 0 {
        return Ok(format!("{player} ({name}) has no Magical Power."));
    }
    let power = (storage["selected_power"].as_str())
        .and_then(item_names::from_id)
        .map_or_else(String::new, |power| format!(", with the power {power}"));
    Ok(format!(
        "{} ({name}) has {} Magical Power{power}.",
        bold(player),
        bold(thousands(magical_power))
    ))
}
