use std::cmp::Reverse;

use serde_json::Value;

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
    "Show a player's Magical Power, the selected power, and the tuning points",
    |core, invocation, now| {
        core.start_lookup(
            Lookup::line(&MAGICAL_POWER, magical_power_answer),
            invocation,
            now,
        )
    },
);

// In the order of the wiki, page Accessory Bag.
const TUNED_STATS: [(&str, &str); 8] = [
    ("health", "Health"),
    ("defense", "Defense"),
    ("walk_speed", "Speed"),
    ("strength", "Strength"),
    ("critical_damage", "Crit Damage"),
    ("critical_chance", "Crit Chance"),
    ("attack_speed", "Attack Speed"),
    ("intelligence", "Intelligence"),
];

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
        "{} ({name}) has {} Magical Power{power}{}.",
        bold(player),
        bold(thousands(magical_power)),
        tuning(&storage["tuning"]["slot_0"])
    ))
}

// Hypixel does not document the slots. The others hold only the templates that the player bought.
fn tuning(slot: &Value) -> String {
    let mut points: Vec<(&str, u64)> = (TUNED_STATS.into_iter())
        .map(|(key, stat)| (stat, experience(&slot[key])))
        .filter(|(_, points)| *points > 0)
        .collect();
    if points.is_empty() {
        return String::new();
    }
    points.sort_by_key(|(_, points)| Reverse(*points));
    let listed: Vec<String> = (points.into_iter())
        .map(|(stat, points)| format!("{stat} {}", thousands(points)))
        .collect();
    format!(", tuning {}", listed.join(", "))
}
