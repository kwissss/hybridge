use super::Definition;
use super::profile_lookups::{listed, lookup};
use super::skyblock::{Answer, experience};
use crate::bridge::answer_style::thousands;
use crate::bridge::bold::bold;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};

pub const KUUDRA: Definition = lookup(
    "kuudra",
    &[],
    "Kuudra",
    "Show a player's Kuudra runs",
    |core, invocation, now| {
        core.start_lookup(Lookup::line(&KUUDRA, kuudra_answer), invocation, now)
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

fn kuudra_answer(profile: &MemberProfile) -> Answer {
    let runs = &profile.member["nether_island_player_data"]["kuudra_completed_tiers"];
    let counts = KUUDRA_TIERS
        .map(|(key, name)| (name.to_string(), thousands(experience(&runs[key]))))
        .to_vec();
    Ok(format!(
        "{} ({}) Kuudra runs, {}",
        bold(&profile.player),
        profile.profile,
        listed(&counts)
    ))
}
