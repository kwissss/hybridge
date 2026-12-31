use std::cmp::Reverse;

use serde_json::Value;

use super::Definition;
use super::profile_lookups::lookup;
use super::skyblock::{Answer, experience};
use crate::bridge::answer_style::{decimals, thousands};
use crate::bridge::bold::bold;
use crate::bridge::item_names;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};

pub const ACCESSORY_POWER: Definition = lookup(
    "ap",
    &["mp"],
    "Accessory Power",
    "Show a player's Accessory Power, the selected power, and the tuning",
    |core, invocation, now| {
        core.start_lookup(
            Lookup::line(&ACCESSORY_POWER, accessory_power_answer),
            invocation,
            now,
        )
    },
);

// In the order of the wiki, page Accessory Bag, with the tenths that one tuning point gives.
const TUNED_STATS: [(&str, &str, u64); 8] = [
    ("health", "Health", 50),
    ("defense", "Defense", 10),
    ("walk_speed", "Speed", 15),
    ("strength", "Strength", 10),
    ("critical_damage", "Crit Damage", 10),
    ("critical_chance", "Crit Chance", 2),
    ("attack_speed", "Attack Speed", 3),
    ("intelligence", "Intelligence", 20),
];

fn accessory_power_answer(profile: &MemberProfile) -> Answer {
    let (player, name) = (&profile.player, &profile.profile);
    let storage = &profile.member["accessory_bag_storage"];
    // Hypixel gives the highest one that the player ever had, and not the current one.
    let accessory_power = experience(&storage["highest_magical_power"]);
    if accessory_power == 0 {
        return Ok(format!("{player} ({name}) has no Accessory Power."));
    }
    let power = (storage["selected_power"].as_str())
        .and_then(item_names::from_id)
        .map_or_else(String::new, |power| format!(", power {power}"));
    Ok(format!(
        "{} ({name}) has {} Accessory Power{power}{}.",
        bold(player),
        bold(thousands(accessory_power)),
        tuning(&storage["tuning"]["slot_0"])
    ))
}

// Hypixel does not document the slots. The first one is what the game shows as the tuning.
fn tuning(slot: &Value) -> String {
    let mut tuned: Vec<(u64, u64, &str)> = (TUNED_STATS.into_iter())
        .map(|(key, stat, tenths)| (experience(&slot[key]), tenths, stat))
        .filter(|(points, ..)| *points > 0)
        .collect();
    if tuned.is_empty() {
        return String::new();
    }
    tuned.sort_by_key(|(points, ..)| Reverse(*points));
    let listed: Vec<String> = (tuned.into_iter())
        .map(|(points, tenths, stat)| {
            let gained = points as f64 * tenths as f64 / 10.0;
            format!("+{} {stat}", decimals(gained))
        })
        .collect();
    format!(", tuning {}", listed.join(", "))
}
