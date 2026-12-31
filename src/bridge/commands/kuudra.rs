use serde_json::Value;

use super::Definition;
use super::profile_lookups::lookup;
use super::skyblock::{Answer, kinds};
use crate::bridge::answer_style::noun;
use crate::bridge::bold::bold;
use crate::bridge::gains::Count;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};

pub const KUUDRA: Definition = lookup(
    "kuudra",
    &[],
    "Kuudra",
    "Show a player's Kuudra runs",
    |core, invocation, now| {
        let lookup = Lookup::with_gains(&KUUDRA, kuudra_numbers, kuudra_answer);
        core.start_lookup(lookup, invocation, now)
    },
);

// Each tier by its name in the profile and in the game.
pub(super) const KUUDRA_TIERS: [(&str, &str); 5] = [
    ("none", "Basic"),
    ("hot", "Hot"),
    ("burning", "Burning"),
    ("fiery", "Fiery"),
    ("infernal", "Infernal"),
];

fn kuudra_numbers(member: &Value) -> [Option<u64>; 5] {
    let runs = &member["nether_island_player_data"]["kuudra_completed_tiers"];
    kinds(runs, KUUDRA_TIERS.map(|(key, _)| key))
}

fn kuudra_answer(profile: &MemberProfile, counts: [Count; 5]) -> Answer {
    let total: Count = counts.into_iter().sum();
    let tiers: Vec<String> = (KUUDRA_TIERS.iter().zip(counts))
        .map(|((_, name), count)| format!("{name} {count}"))
        .collect();
    Ok(format!(
        "{} ({}) {} Kuudra {}, {}",
        bold(&profile.player),
        profile.profile,
        total.bold(),
        noun(total.number, "run", "runs"),
        tiers.join(", ")
    ))
}
