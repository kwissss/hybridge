use std::time::Instant;

use serde_json::Value;

use super::profile_lookups::lookup;
use super::skyblock::{api_off, experience, level_of};
use super::{Argument, Definition, Invocation, Kind, PLAYER};
use crate::bridge::answer_style::thousands;
use crate::bridge::bold::{bold, on_discord};
use crate::bridge::collections::{Collection, Collections};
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

// Hypixel lists each tier that a member unlocked as the ID of the item and the tier, such as
// `MITHRIL_ORE_9`. The tier can be above the last one, and an entry with -1 is no tier.
fn unlocked_tier(unlocked: &Value, item: &str) -> Option<usize> {
    (unlocked.as_array()?.iter())
        .filter_map(|tier| {
            tier.as_str()?
                .strip_prefix(item)?
                .strip_prefix('_')?
                .parse()
                .ok()
        })
        .max()
}

// Pridge redraws a line in the exact shape of its rule for a next tier as a block. A co-op shares
// its tiers but not the amount, so the line has the player's own.
pub fn collection_answer(
    profile: &MemberProfile,
    collection: &Collection,
) -> Result<CommandAnswer, String> {
    let Collection { item, name, tiers } = collection;
    let own = &profile.member["collection"];
    if !own.is_object() {
        return Err(api_off("Collections", &profile.player, &profile.profile));
    }
    let own = experience(&own[item]);
    let others = &profile.others;
    let total = own
        + others
            .iter()
            .map(|other| experience(&other.collection[item]))
            .sum::<u64>();
    // The total misses the members without collections, and the unlocked tiers can lag behind it.
    let tier = std::iter::once(&profile.member["player_data"]["unlocked_coll_tiers"])
        .chain(others.iter().map(|other| &other.unlocked_collection_tiers))
        .filter_map(|unlocked| unlocked_tier(unlocked, item))
        .fold(level_of(total, tiers), usize::max);
    let player = format!("{} ({})", bold(&profile.player), profile.profile);
    let amount = bold(thousands(own));
    let line = match tiers.get(tier) {
        Some(next) => format!(
            "{name} data for {player}: {}/{} ({amount}/{})",
            bold(tier),
            tiers.len(),
            thousands(*next)
        ),
        None => format!("{player} has {amount} {name}."),
    };
    let mut post = on_discord(&line);
    if !others.is_empty() && others.iter().all(|other| other.collection.is_object()) {
        post.push_str(&format!("\n-# {} with the co-op", thousands(total)));
    }
    Ok(CommandAnswer::in_game(line).posted_as(post))
}
