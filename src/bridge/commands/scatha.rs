use serde_json::Value;

use super::Definition;
use super::mob_kills::kills_of;
use super::profile_lookups::lookup;
use super::skyblock::Answer;
use crate::bridge::answer_style::noun;
use crate::bridge::bold::bold;
use crate::bridge::gains::Count;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};

pub const SCATHA: Definition = lookup(
    "scatha",
    &["scathas"],
    "Scathas",
    "Show how many Stoneworms and Scathas a player killed",
    |core, invocation, now| {
        let lookup = Lookup::with_gains(&SCATHA, scatha_numbers, scatha_answer);
        core.start_lookup(lookup, invocation, now)
    },
);

// The game calls the worm a Stoneworm, and its ID kept the old name.
fn scatha_numbers(member: &Value) -> [Option<u64>; 2] {
    kills_of(member, ["worm", "scatha"])
}

fn scatha_answer(profile: &MemberProfile, [worms, scathas]: [Count; 2]) -> Answer {
    let (player, name) = (&profile.player, &profile.profile);
    let all = worms.number + scathas.number;
    if all == 0 {
        return Ok(format!(
            "{player} ({name}) has killed no Stoneworms and no Scathas."
        ));
    }
    let share = (scathas.number as f64 * 100.0 / all as f64).round();
    Ok(format!(
        "{} ({name}) killed {} {} and {} {} ({share}%).",
        bold(player),
        worms.bold(),
        noun(worms.number, "Stoneworm", "Stoneworms"),
        scathas.bold(),
        noun(scathas.number, "Scatha", "Scathas"),
    ))
}
