use std::time::Instant;

use super::profile_lookups::lookup;
use super::skyblock::{Answer, api_off, experience};
use super::{Argument, Definition, Invocation, Kind, PLAYER};
use crate::bridge::answer_style::thousands;
use crate::bridge::bold::bold;
use crate::bridge::lookup_answers::MemberProfile;
use crate::bridge::sack_items::SackItems;
use crate::bridge::{Action, CommandAnswer, Core};

pub const SACK: Definition = Definition {
    arguments: &[
        PLAYER,
        Argument {
            name: "item",
            description: "An item, such as Mithril",
            max_length: 100,
            required: true,
            kind: Kind::Rest,
        },
    ],
    takes_profile: false,
    ..lookup(
        "sack",
        &["sacks"],
        "Sack",
        "Show how much of an item a player has in their sacks",
        sack,
    )
};

fn sack(core: &mut Core, mut invocation: Invocation, now: Instant) -> Vec<Action> {
    if let Some(typed) = invocation.arguments.get_mut(1).map(std::mem::take) {
        return core.ask_list::<SackItems>(&typed, invocation, now);
    }
    let prefix = core.settings.command_prefix();
    let hint = format!("Name a player and an item, for example {prefix}sack PolarBlunk Mithril.");
    core.answer(invocation.requester, CommandAnswer::in_game(hint))
}

pub fn sack_answer(profile: &MemberProfile, name: &str, ids: &[String]) -> Answer {
    let counts = &profile.member["inventory"]["sacks_counts"];
    // A player who never had a sack has no counts either.
    if !counts.is_object() {
        return Err(api_off("Inventory", &profile.player, &profile.profile));
    }
    let amount: u64 = ids.iter().map(|id| experience(&counts[id])).sum();
    let (player, profile) = (&profile.player, &profile.profile);
    Ok(match amount {
        0 => format!("{player} ({profile}) has no {name} in sacks."),
        amount => format!(
            "{} ({profile}) has {} {name} in sacks.",
            bold(player),
            bold(thousands(amount))
        ),
    })
}
