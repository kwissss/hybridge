use std::time::Instant;

use serde_json::Value;

use super::profile_lookups::lookup;
use super::skyblock::{Answer, amount};
use super::{Argument, Definition, Invocation, Kind, OPTIONAL_PLAYER};
use crate::bridge::bestiary::Bestiary;
use crate::bridge::bold::bold;
use crate::bridge::gains::Count;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};
use crate::bridge::{Action, Core};

pub const BESTIARY: Definition = Definition {
    arguments: &[
        OPTIONAL_PLAYER,
        Argument {
            name: "family",
            description: "A mob or an area, such as Wiki Tiki or Lotus Atoll",
            max_length: 100,
            required: false,
            kind: Kind::Rest,
        },
    ],
    takes_profile: false,
    ..lookup(
        "bestiary",
        &["be"],
        "Bestiary",
        "Show a player's bestiary milestone, or one family or area",
        bestiary,
    )
};

fn bestiary(core: &mut Core, mut invocation: Invocation, now: Instant) -> Vec<Action> {
    match invocation.arguments.get_mut(1).map(std::mem::take) {
        Some(typed) => core.ask_list::<Bestiary>(&typed, invocation, now),
        None => {
            let lookup = Lookup::with_gains(&BESTIARY, bestiary_numbers, bestiary_answer);
            core.start_lookup(lookup, invocation, now)
        }
    }
}

// The profile has no field for the milestone itself, which can be higher until the player claims its
// reward.
fn bestiary_numbers(member: &Value) -> [Option<u64>; 1] {
    [amount(
        &member["bestiary"]["milestone"]["last_claimed_milestone"],
    )]
}

fn bestiary_answer(profile: &MemberProfile, [claimed]: [Count; 1]) -> Answer {
    let (player, name) = (&profile.player, &profile.profile);
    if claimed.number == 0 {
        return Ok(format!(
            "{player} ({name}) has claimed no bestiary milestone."
        ));
    }
    Ok(format!(
        "{} ({name}) bestiary milestone {}, counting claimed rewards",
        bold(player),
        claimed.bold()
    ))
}
