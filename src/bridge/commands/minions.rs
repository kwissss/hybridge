use std::collections::HashSet;

use serde_json::Value;

use super::Definition;
use super::profile_lookups::lookup;
use super::skyblock::level_of;
use crate::bridge::answer_style::{noun, thousands};
use crate::bridge::bold::bold;
use crate::bridge::gains::Count;
use crate::bridge::lookup_answers::{Lookup, MemberProfile, ProfileData, line_with_gains};

pub const MINIONS: Definition = lookup(
    "minions",
    &["minion"],
    "Minions",
    "Show the unique minions of a player's co-op",
    |core, invocation, now| {
        let numbers = |data: ProfileData| vec![unique_minions(data)];
        let lookup = Lookup::with_counts(&MINIONS, numbers, |profile, counts, settings, _| {
            line_with_gains(counts, profile.age, settings, |counts| {
                Ok(minions_line(profile, counts[0]))
            })
        });
        core.start_lookup(lookup, invocation, now)
    },
);

// The slots of a new island, and the unique minions for each further one, from the wiki page Minions.
const FIRST_SLOTS: u64 = 5;
const SLOT_CRAFTS: [u64; 22] = [
    5, 15, 30, 50, 75, 100, 125, 150, 175, 200, 225, 250, 275, 300, 350, 400, 450, 500, 550, 600,
    650, 700,
];

// None when no member of the co-op has a list of them.
fn unique_minions(ProfileData { member, others, .. }: ProfileData) -> Option<u64> {
    let own = &member["player_data"]["crafted_generators"];
    let mut lists = std::iter::once(own)
        .chain(others.iter().map(|other| &other.crafted_minions))
        .filter_map(Value::as_array)
        .peekable();
    lists.peek()?;
    let crafted: HashSet<&str> = lists.flatten().filter_map(Value::as_str).collect();
    Some(crafted.len() as u64)
}

fn minions_line(profile: &MemberProfile, crafted: Count) -> String {
    let (player, name) = (&profile.player, &profile.profile);
    let count = crafted.number;
    if count == 0 {
        return format!("No minions found for {player} ({name}).");
    }
    let minions = noun(count, "minion", "minions");
    let mut line = format!(
        "{} ({name}) {} unique {minions}",
        bold(player),
        crafted.bold()
    );
    let bought = profile.bought_minion_slots;
    let slots = FIRST_SLOTS + level_of(count, &SLOT_CRAFTS) as u64 + bought;
    line.push_str(&format!(", {} minion slots", bold(thousands(slots))));
    if bought > 0 {
        line.push_str(&format!(" ({} bought)", thousands(bought)));
    }
    if let Some(next) = SLOT_CRAFTS.iter().find(|crafts| **crafts > count) {
        line.push_str(&format!(", next slot at {next}"));
    }
    line
}
