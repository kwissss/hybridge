use std::time::Instant;

use serde_json::Value;

use super::floor::{FLOORS, floor_answer, floor_runs};
use super::profile_lookups::lookup;
use super::skyblock::{Answer, choice, kinds};
use super::{Definition, Invocation, OPTIONAL_PLAYER};
use crate::bridge::gains::Count;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};
use crate::bridge::{Action, Core};

pub const PERSONAL_BEST: Definition = Definition {
    arguments: &[
        OPTIONAL_PLAYER,
        choice("floor", "One floor, such as M7", &FLOORS),
    ],
    word_first: true,
    ..lookup(
        "pb",
        &[],
        "Personal Best",
        "Show a player's best times on a dungeon floor, or on their highest one",
        personal_best,
    )
};

fn floor_at(word: &str) -> Option<usize> {
    (FLOORS.iter()).position(|floor| floor.eq_ignore_ascii_case(word))
}

fn personal_best(core: &mut Core, mut invocation: Invocation, now: Instant) -> Vec<Action> {
    let floor = match invocation.arguments.as_slice() {
        [_, floor] => floor_at(floor),
        // An only word that is a floor asks about the caller.
        [word] => {
            let floor = floor_at(word);
            if floor.is_some() {
                invocation.arguments.clear();
            }
            floor
        }
        _ => None,
    };
    let lookup = Lookup::with_gains(&PERSONAL_BEST, completions, move |profile, completions| {
        personal_best_answer(profile, floor, completions)
    });
    core.start_lookup(lookup, invocation, now)
}

fn completions(member: &Value) -> [Option<u64>; FLOORS.len()] {
    FLOORS.map(|floor| {
        let (runs, number) = floor_runs(member, floor);
        let [completions] = kinds(&runs["tier_completions"], [number]);
        completions
    })
}

fn personal_best_answer(
    profile: &MemberProfile,
    floor: Option<usize>,
    completions: [Count; FLOORS.len()],
) -> Answer {
    // The floors go up from F1 to M7.
    let highest = || (completions.iter()).rposition(|count| count.number > 0);
    match floor.or_else(highest) {
        Some(at) => floor_answer(profile, FLOORS[at], completions[at]),
        None => Ok(format!(
            "{} ({}) has completed no dungeon floor.",
            profile.player, profile.profile
        )),
    }
}
