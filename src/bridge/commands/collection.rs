use std::time::Instant;

use serde_json::Value;

use super::profile_lookups::lookup;
use super::skyblock::{api_off, experience, kinds, level_of};
use super::{Argument, Definition, Invocation, Kind, PLAYER};
use crate::bridge::answer_style::thousands;
use crate::bridge::bold::bold;
use crate::bridge::collections::{Collection, Collections};
use crate::bridge::gains::{Count, line_and_text};
use crate::bridge::lookup_answers::MemberProfile;
use crate::bridge::{Action, CommandAnswer, Core, Settings};

pub const COLLECTION: Definition = Definition {
    other_names: &["collections", "col"],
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
    takes_profile: false,
    ..lookup(
        "collection",
        &["coll"],
        "Collection",
        "Show how much of an item a player collected",
        collection,
    )
};

fn collection(core: &mut Core, mut invocation: Invocation, now: Instant) -> Vec<Action> {
    if let Some(typed) = invocation.arguments.get_mut(1).map(std::mem::take) {
        return core.ask_list::<Collections>(&typed, invocation, now);
    }
    let prefix = core.settings.command_prefix();
    let hint =
        format!("Name a player and a collection, for example {prefix}collection me Mithril.");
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

pub fn own_amount(member: &Value, collection: &Collection) -> Option<u64> {
    let [amount] = kinds(&member["collection"], [&collection.item]);
    amount
}

// Pridge redraws a line in the exact shape of its rule for a next tier as a block, and splits a line
// with a gain at the wrong place. A co-op shares its tiers but not the amount, so the line has the
// player's own.
pub fn collection_answer(
    profile: &MemberProfile,
    collection: &Collection,
    counts: &[Count],
    settings: &Settings,
) -> Result<CommandAnswer, String> {
    let Collection { item, name, tiers } = collection;
    if !profile.member["collection"].is_object() {
        return Err(api_off("Collections", &profile.player, &profile.profile));
    }
    let others = &profile.others;
    let total = counts[0].number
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
    let next = tiers.get(tier);
    let game_shows = |line: &str| next.is_none() && profile.line_fits(line, settings);
    let (line, mut post) = line_and_text(counts, game_shows, |counts| {
        let amount = counts[0].bold();
        Ok(match next {
            Some(next) => format!(
                "{name} data for {player}: {}/{} ({amount}/{})",
                bold(tier),
                tiers.len(),
                thousands(*next)
            ),
            None => format!("{player} has {amount} {name}."),
        })
    })?;
    if !others.is_empty() && others.iter().all(|other| other.collection.is_object()) {
        post.push_str(&format!("\n-# {} with the co-op", thousands(total)));
    }
    Ok(CommandAnswer::in_game(line).posted_as(post))
}
