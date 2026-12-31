use std::cmp::Ordering;
use std::sync::Arc;
use std::time::Instant;

use serde_json::Value;

use super::bestiary_kills::milestone;
use super::profile_lookups::lookup;
use super::skyblock::{Answer, amount};
use super::{Argument, Definition, Invocation, Kind, OPTIONAL_PLAYER};
use crate::bridge::answer_style::thousands;
use crate::bridge::bestiary::{Bestiary, Family};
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
            let lookup = |table: Option<&Bestiary>| {
                let families = table.map(|table| Arc::clone(&table.unique_families));
                Lookup::with_gains(
                    &BESTIARY,
                    move |member| milestones(member, families.as_deref()),
                    bestiary_answer,
                )
            };
            core.look_up_with_list(lookup, invocation, now)
        }
    }
}

// The reached one and the claimed one. The profile has only the claimed one, which is lower until the
// player takes the reward, so the reached one needs the table of the families.
fn milestones(member: &Value, families: Option<&[Family]>) -> [Option<u64>; 2] {
    let claimed = &member["bestiary"]["milestone"]["last_claimed_milestone"];
    [
        families.and_then(|families| milestone(member, families)),
        amount(claimed),
    ]
}

fn bestiary_answer(profile: &MemberProfile, [reached, claimed]: [Count; 2]) -> Answer {
    let (player, name) = (&profile.player, &profile.profile);
    if reached.number == 0 && claimed.number == 0 {
        return Ok(format!(
            "{player} ({name}) has claimed no bestiary milestone."
        ));
    }
    let (milestone, ending) = match reached.number.cmp(&claimed.number) {
        // The table is missing or too old.
        Ordering::Less => (claimed, ", counting claimed rewards".into()),
        Ordering::Equal => (reached, String::new()),
        Ordering::Greater => {
            let claimed = thousands(claimed.number);
            (reached, format!(", {claimed} claimed"))
        }
    };
    Ok(format!(
        "{} ({name}) bestiary milestone {}{ending}",
        bold(player),
        milestone.bold()
    ))
}
