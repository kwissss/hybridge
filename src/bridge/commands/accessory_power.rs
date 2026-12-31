use std::cmp::Reverse;

use serde_json::Value;

use super::Definition;
use super::profile_lookups::lookup;
use super::skyblock::experience;
use crate::bridge::answer_style::{decimals, thousands};
use crate::bridge::bold::bold;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};
use crate::bridge::{CommandAnswer, Settings, item_names};

pub const ACCESSORY_POWER: Definition = Definition {
    other_names: &[
        "acc",
        "accessories",
        "talisman",
        "talismans",
        "magicpower",
        "power",
    ],
    ..lookup(
        "ap",
        &["mp"],
        "Accessory Power",
        "Show a player's Accessory Power, the selected power, and the tuning",
        |core, invocation, now| {
            let lookup = Lookup::new(&ACCESSORY_POWER, |profile, settings, _| {
                let line = accessory_power_line(profile, settings);
                Ok(CommandAnswer::in_game(line))
            });
            core.start_lookup(lookup, invocation, now)
        },
    )
};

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

// Hypixel gives the highest one that the player ever had, and not the current one.
pub(super) fn accessory_power(member: &Value) -> u64 {
    experience(&member["accessory_bag_storage"]["highest_magical_power"])
}

fn accessory_power_line(profile: &MemberProfile, settings: &Settings) -> String {
    let (player, name) = (&profile.player, &profile.profile);
    let storage = &profile.member["accessory_bag_storage"];
    let accessory_power = accessory_power(&profile.member);
    if accessory_power == 0 {
        return format!("{player} ({name}) has no Accessory Power.");
    }
    let power = (storage["selected_power"].as_str())
        .and_then(item_names::from_id)
        .map_or_else(String::new, |power| format!(", power {power}"));
    let line = |tuning: &str| {
        format!(
            "{} ({name}) has {} Accessory Power{power}{tuning}.",
            bold(player),
            bold(thousands(accessory_power)),
        )
    };
    let stats = tuned_stats(&storage["tuning"]["slot_0"]);
    let tuning = |shown: usize| format!(", tuning {}", stats[..shown].join(", "));
    // All stats fit, but not always together with the age of old data.
    (1..=stats.len())
        .rev()
        .map(|shown| line(&tuning(shown)))
        .find(|line| !profile.stands_in() || profile.line_fits(line, settings))
        .unwrap_or_else(|| line(""))
}

// Hypixel does not document the slots. The first one is what the game shows as the tuning.
fn tuned_stats(slot: &Value) -> Vec<String> {
    let mut tuned: Vec<(u64, u64, &str)> = (TUNED_STATS.into_iter())
        .map(|(key, stat, tenths)| (experience(&slot[key]), tenths, stat))
        .filter(|(points, ..)| *points > 0)
        .collect();
    tuned.sort_by_key(|(points, ..)| Reverse(*points));
    (tuned.into_iter())
        .map(|(points, tenths, stat)| {
            let gained = points as f64 * tenths as f64 / 10.0;
            format!("+{} {stat}", decimals(gained))
        })
        .collect()
}
