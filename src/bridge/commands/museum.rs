use std::time::Instant;

use serde_json::Value;

use super::profile_lookups::lookup;
use super::skyblock::{Answer, experience};
use super::{Definition, Invocation};
use crate::bridge::answer_style::{noun, shortened};
use crate::bridge::bold::bold;
use crate::bridge::gains::Count;
use crate::bridge::lookup_answers::Lookup;
use crate::bridge::other_counts::{OtherCount, ProfileCount};
use crate::bridge::{Action, Core};

pub const MUSEUM: Definition = lookup(
    "museum",
    &[],
    "Museum",
    "Show how many items a player donated to the museum, and their value",
    museum,
);

fn museum(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let lookup = Lookup::of_profile_count(&MUSEUM, |player, profile| {
        ProfileCount::Museum(OtherCount::new(donated_items, move |museum| {
            let value = (museum.as_ref()).map(|museum| experience(&museum["value"]));
            move |items| museum_answer(&player, &profile, value, items)
        }))
    });
    core.start_lookup(lookup, invocation, now)
}

fn donated_items(museum: &Option<Value>) -> Option<u64> {
    (museum.as_ref()?["items"].as_object()).map(|items| items.len() as u64)
}

// The value is None without a museum.
fn museum_answer(player: &str, profile: &str, value: Option<u64>, items: Count) -> Answer {
    let value = value.ok_or_else(|| {
        format!("No museum found for {player} ({profile}). They never used it, or its API is off.")
    })?;
    if items.number == 0 {
        return Ok(format!(
            "{player} ({profile}) has donated no items to the museum."
        ));
    }
    Ok(format!(
        "{} ({profile}) donated {} {} to the museum, worth {}.",
        bold(player),
        items.bold(),
        noun(items.number, "item", "items"),
        bold(shortened(value)),
    ))
}
