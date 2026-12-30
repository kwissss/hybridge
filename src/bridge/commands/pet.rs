use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use super::pet_levels::pet_level;
use super::profile_lookups::lookup;
use super::skyblock::{Answer, experience, with_overflow};
use super::{Definition, Invocation};
use crate::bridge::answer_style::thousands;
use crate::bridge::bold::bold;
use crate::bridge::item_list::ItemList;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};
use crate::bridge::{Action, Core, item_names};

pub const PET: Definition = lookup(
    "pet",
    &["pets"],
    "Pet",
    "Show the pet that a player has out",
    pet,
);

fn pet(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    core.look_up_with_list(with_names, invocation, now)
}

fn with_names(items: Option<&ItemList>) -> Lookup {
    let names = items.map(|items| Arc::clone(&items.names_by_id));
    Lookup::line(&PET, move |profile| pet_answer(profile, names.as_deref()))
}

fn pet_answer(profile: &MemberProfile, names: Option<&HashMap<String, String>>) -> Answer {
    let (player, name) = (&profile.player, &profile.profile);
    let pets = profile.member["pets_data"]["pets"].as_array();
    let Some(pet) = (pets.into_iter().flatten()).find(|pet| pet["active"] == true) else {
        return Ok(format!("{player} ({name}) has no pet out."));
    };
    let text = |key: &str| pet[key].as_str().unwrap_or_default();
    let held = text("heldItem");
    let kind = text("type");
    let tier = match text("tier") {
        tier if held == "PET_ITEM_TIER_BOOST" => boosted(kind, tier),
        tier => tier,
    };
    let (level, last) = pet_level(kind, tier, experience(&pet["exp"]));
    let shown: Vec<String> = std::iter::once(thousands(level.min(last)))
        .chain([tier, kind].into_iter().filter_map(item_names::from_id))
        .collect();
    let mut line = format!(
        "{} ({name}) has a level {} out{}",
        bold(player),
        bold(shown.join(" ")),
        with_overflow(level, last)
    );
    if let Some(item) = names.and_then(|names| names.get(held)) {
        let article = if item.starts_with(['A', 'E', 'I', 'O', 'U']) {
            "an"
        } else {
            "a"
        };
        line.push_str(&format!(", with {article} {item}"));
    }
    Ok(format!("{line}."))
}

// A Tier Boost raises only the Bingo Pet to Mythic, and no pet above it, from the wiki page Tier
// Boost.
fn boosted<'a>(kind: &str, tier: &'a str) -> &'a str {
    match tier {
        "COMMON" => "UNCOMMON",
        "UNCOMMON" => "RARE",
        "RARE" => "EPIC",
        "EPIC" => "LEGENDARY",
        "LEGENDARY" if kind == "BINGO" => "MYTHIC",
        other => other,
    }
}
