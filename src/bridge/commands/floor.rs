use std::time::{Duration, Instant};

use serde_json::Value;

use super::profile_lookups::lookup;
use super::skyblock::{Answer, experience, kinds};
use super::{Argument, Definition, Invocation, Kind, OPTIONAL_PLAYER};
use crate::bridge::answer_style::duration;
use crate::bridge::bold::bold;
use crate::bridge::gains::Count;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};
use crate::bridge::{Action, Core};

pub(super) const FLOORS: [&str; 14] = [
    "F1", "F2", "F3", "F4", "F5", "F6", "F7", "M1", "M2", "M3", "M4", "M5", "M6", "M7",
];

pub const FLOOR: Definition = Definition {
    arguments: &[
        Argument {
            name: "floor",
            description: "A floor, or a Master Mode floor",
            max_length: 2,
            required: true,
            kind: Kind::Choice(&FLOORS),
        },
        OPTIONAL_PLAYER,
    ],
    prefix_names: &[FLOORS.split_at(7).0, FLOORS.split_at(7).1],
    ..lookup(
        "floor",
        &[],
        "Dungeon Floor",
        "Show a player's runs of a dungeon floor",
        floor,
    )
};

fn floor(core: &mut Core, mut invocation: Invocation, now: Instant) -> Vec<Action> {
    // A lookup takes its player from the first argument, so the floor in front comes out.
    let mut arguments = invocation.arguments.into_iter();
    let floor = arguments.next().unwrap_or_default();
    invocation.arguments = arguments.collect();
    core.start_lookup(floor_lookup(floor), invocation, now)
}

pub(super) fn floor_lookup(floor: String) -> Lookup {
    let counted = floor.clone();
    Lookup::with_gains(
        &FLOOR,
        move |member| [floor_completions(member, &counted)],
        move |profile, [completions]| floor_answer(profile, &floor, completions),
    )
}

fn floor_runs<'a, 'b>(member: &'a Value, floor: &'b str) -> (&'a Value, &'b str) {
    let (kind, number) = match floor.strip_prefix('M') {
        Some(number) => ("master_catacombs", number),
        None => ("catacombs", floor.trim_start_matches('F')),
    };
    (&member["dungeons"]["dungeon_types"][kind], number)
}

pub(super) fn floor_completions(member: &Value, floor: &str) -> Option<u64> {
    let (runs, number) = floor_runs(member, floor);
    kinds(&runs["tier_completions"], [number])[0]
}

pub(super) fn floor_answer(profile: &MemberProfile, floor: &str, completions: Count) -> Answer {
    let (runs, number) = floor_runs(&profile.member, floor);
    let (player, name) = (&profile.player, &profile.profile);
    if completions.number == 0 {
        return Ok(format!("{player} ({name}) has no {floor} completions."));
    }
    let [fastest, s, s_plus] =
        ["fastest_time", "fastest_time_s", "fastest_time_s_plus"].map(|key| {
            let milliseconds = &runs[key][number];
            if milliseconds.is_number() {
                duration(Duration::from_millis(experience(milliseconds)))
            } else {
                "none".into()
            }
        });
    let time = |time: &String| match time.as_str() {
        "none" => time.clone(),
        time => bold(time),
    };
    // Pridge redraws a line in the exact shape of its floor rule as a block.
    Ok(format!(
        "{floor} data for {} ({name}): Completions: {} | Fastest time: {} | \
         Fastest time (S): {} | Fastest time (S+): {}",
        bold(player),
        completions.bold(),
        time(&fastest),
        time(&s),
        time(&s_plus)
    ))
}
