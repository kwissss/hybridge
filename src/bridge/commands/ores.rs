use std::cmp::Reverse;
use std::time::SystemTime;

use serde_json::Value;

use super::Definition;
use super::profile_lookups::lookup;
use super::skyblock::{Answer, amount, experience};
use crate::bridge::answer_style::{noun, thousands};
use crate::bridge::bold::bold;
use crate::bridge::cards::unix;
use crate::bridge::gains::Count;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};

pub const ORES: Definition = lookup(
    "ores",
    &["ore"],
    "Ores",
    "Show how many ores a player mined",
    |core, invocation, now| {
        let lookup = Lookup::with_gains_and_time(&ORES, ores_numbers, ores_answer);
        core.start_lookup(lookup, invocation, now)
    },
);

// A profile keeps the count of an older day.
fn today(profile: &MemberProfile, kind: &str, wall: SystemTime) -> u64 {
    let mining = &profile.member["mining_core"];
    // In days since 1970, in UTC.
    let day = mining[format!("daily_ores_mined_day{kind}")].as_u64();
    if day == Some(unix(wall) / 86_400) {
        experience(&mining[format!("daily_ores_mined{kind}")])
    } else {
        0
    }
}

// The kinds that Hypixel counts apart, by the end of their keys.
const KINDS: [(&str, &str); 3] = [
    ("Gemstone", "_gemstone"),
    ("Mithril", "_mithril_ore"),
    ("Glacite", "_glacite"),
];

fn kinds_of_today(profile: &MemberProfile, wall: SystemTime) -> String {
    let mut kinds = KINDS.map(|(name, key)| (name, today(profile, key, wall)));
    kinds.sort_by_key(|(_, count)| Reverse(*count));
    let shown: Vec<String> = (kinds.iter())
        .filter(|(_, count)| *count > 0)
        .map(|(name, count)| format!("{name} {}", thousands(*count)))
        .collect();
    if shown.is_empty() {
        return String::new();
    }
    format!(" ({})", shown.join(", "))
}

fn ores_numbers(member: &Value) -> [Option<u64>; 1] {
    [amount(
        &member["player_stats"]["pets"]["milestone"]["ores_mined"],
    )]
}

fn ores_answer(profile: &MemberProfile, [total]: [Count; 1], wall: SystemTime) -> Answer {
    let (player, name) = (&profile.player, &profile.profile);
    if total.number == 0 {
        return Ok(format!("No ores found for {player} ({name})."));
    }
    let ores = noun(total.number, "ore", "ores");
    let mut line = format!("{} ({name}) {} {ores} mined", bold(player), total.bold());
    let today = today(profile, "", wall);
    if today > 0 {
        let kinds = kinds_of_today(profile, wall);
        line.push_str(&format!(", {} today{kinds}", thousands(today)));
    }
    Ok(line)
}
