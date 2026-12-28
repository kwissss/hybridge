use std::time::Instant;

use serde_json::Value;

use super::profile_lookups::lookup;
use super::skyblock::{api_off, experience, level_of};
use super::{Argument, Definition, Invocation, Kind, PLAYER};
use crate::bridge::answer_style::thousands;
use crate::bridge::bold::{bold, on_discord};
use crate::bridge::collections::{Collection, Collections};
use crate::bridge::discord_text::OutsideText;
use crate::bridge::lookup_answers::MemberProfile;
use crate::bridge::{Action, CommandAnswer, Core};

pub const COLLECTION: Definition = Definition {
    arguments: &[
        PLAYER,
        Argument {
            name: "item",
            description: "A collection, such as Mithril",
            max_length: 100,
            required: true,
            kind: Kind::Rest,
        },
    ],
    ..lookup(
        "collection",
        &["coll"],
        "Collection",
        "Show how much of an item a player collected",
        collection,
    )
};

pub(super) const COMMANDS: &[Definition] = &[COLLECTION];

fn collection(core: &mut Core, mut invocation: Invocation, now: Instant) -> Vec<Action> {
    if let Some(typed) = invocation.arguments.get_mut(1).map(std::mem::take) {
        return core.ask_list::<Collections>(&typed, invocation, now);
    }
    let prefix = core.settings.command_prefix();
    let hint = format!(
        "Name a player and a collection, for example {prefix}collection PolarBlunk Mithril."
    );
    core.answer(invocation.requester, CommandAnswer::in_game(hint))
}

// Pridge redraws a line in the exact shape of one of its two collection rules as a block. A co-op
// shares its collections, so the amount is that of all its members.
pub fn collection_answer(
    profile: &MemberProfile,
    collection: &Collection,
) -> Result<CommandAnswer, String> {
    let Collection { item, name, tiers } = collection;
    let own = &profile.member["collection"];
    if !own.is_object() {
        return Err(api_off("Collections", profile));
    }
    let own = experience(&own[item]);
    let others = &profile.others_collections;
    let amount = own
        + others
            .iter()
            .map(|other| experience(&other[item]))
            .sum::<u64>();
    let tier = level_of(amount, tiers);
    let amount = bold(thousands(amount));
    let of_player = format!(
        "{name} data for {} ({})",
        bold(&profile.player),
        profile.profile
    );
    let tiers_reached = format!("{}/{}", bold(tier), tiers.len());
    let (line, post) = match tiers.get(tier) {
        Some(next) => {
            let line = format!(
                "{of_player}: {tiers_reached} ({amount}/{})",
                thousands(*next)
            );
            (line.clone(), line)
        }
        // The rule of Pridge needs the tier, which says nothing more at the last one.
        None => (
            format!("{of_player}: {tiers_reached} ({amount})"),
            format!("{of_player}: {amount}"),
        ),
    };
    let mut post = on_discord(&post);
    if !others.is_empty() {
        let detail = if others.iter().all(Value::is_object) {
            let player = OutsideText::from(&profile.player);
            format!("{player} collected {} of it", thousands(own))
        } else {
            "Hypixel gives no collections for at least one co-op member, so the amount may be too low"
                .into()
        };
        post.push_str(&format!("\n-# {detail}"));
    }
    Ok(CommandAnswer::in_game(line).posted_as(post))
}
