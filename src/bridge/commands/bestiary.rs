use std::time::Instant;

use super::profile_lookups::lookup;
use super::skyblock::{Answer, experience};
use super::{Argument, Definition, Invocation, Kind, OPTIONAL_PLAYER};
use crate::bridge::answer_style::thousands;
use crate::bridge::bestiary::Bestiary;
use crate::bridge::bold::bold;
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
        None => core.start_lookup(Lookup::line(&BESTIARY, bestiary_answer), invocation, now),
    }
}

fn bestiary_answer(profile: &MemberProfile) -> Answer {
    let (player, name) = (&profile.player, &profile.profile);
    let milestone = &profile.member["bestiary"]["milestone"]["last_claimed_milestone"];
    // The profile has no field for the milestone itself, which can be higher until the player
    // claims its reward.
    Ok(match experience(milestone) {
        0 => format!("{player} ({name}) has claimed no bestiary milestone."),
        claimed => format!(
            "{} ({name}) bestiary milestone {}, counting claimed rewards",
            bold(player),
            bold(thousands(claimed))
        ),
    })
}
