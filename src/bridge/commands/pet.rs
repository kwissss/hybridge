use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use serde_json::Value;

use super::pet_levels::{pet_level, rarity};
use super::profile_lookups::lookup;
use super::skyblock::{Answer, experience, with_overflow};
use super::{Argument, Definition, Invocation, Kind, OPTIONAL_PLAYER};
use crate::bridge::answer_style::thousands;
use crate::bridge::bold::bold;
use crate::bridge::item_list::ItemList;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};
use crate::bridge::{Action, Core, item_names};

pub const PET: Definition = Definition {
    arguments: &[
        OPTIONAL_PLAYER,
        Argument {
            name: "pet",
            description: "One pet, such as Golden Dragon",
            max_length: 100,
            required: false,
            kind: Kind::Rest,
        },
    ],
    ..lookup(
        "pet",
        &["pets"],
        "Pet",
        "Show the pet that a player has out, or their best one of a kind",
        pet,
    )
};

fn pet(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let typed = (invocation.arguments.get(1).cloned()).filter(|typed| !letters(typed).is_empty());
    let with_names = move |items: Option<&ItemList>| {
        let names = items.map(|items| Arc::clone(&items.names_by_id));
        Lookup::line(&PET, move |profile| {
            pet_answer(profile, typed.as_deref(), names.as_deref())
        })
    };
    core.look_up_with_list(with_names, invocation, now)
}

fn letters(text: &str) -> String {
    (text.chars().filter(|letter| letter.is_alphanumeric()))
        .flat_map(char::to_lowercase)
        .collect()
}

// The name in the game can differ from the ID, as T-Rex does from TYRANNOSAURUS.
fn is_named(pet: &Value, typed: &str) -> bool {
    let kind = pet["type"].as_str().unwrap_or_default();
    let known = [kind.to_string(), item_names::pet_name(kind)];
    known.iter().any(|name| letters(name) == typed)
}

// The pet of the longest start of the words that names one. The rest can be a text against
// Hypixel's repeat filter.
fn named<'a>(pets: &'a [Value], typed: &str) -> Option<&'a Value> {
    let words: Vec<&str> = typed.split_whitespace().collect();
    // A Skeleton is no Skeleton Horse.
    let whole = letters(typed);
    let shortest = (item_names::LONG_PETS.iter())
        .map(|pet| letters(pet))
        .filter(|pet| whole.starts_with(pet))
        .map(|pet| pet.len())
        .max()
        .unwrap_or(0);
    (1..=words.len()).rev().find_map(|count| {
        let typed = letters(&words[..count].concat());
        if typed.len() < shortest {
            return None;
        }
        (pets.iter())
            .filter(|pet| is_named(pet, &typed))
            .max_by_key(|pet| {
                let (level, last) = level_and_last(pet);
                (level.min(last), rarity(tier(pet)), experience(&pet["exp"]))
            })
    })
}

fn text<'a>(pet: &'a Value, key: &str) -> &'a str {
    pet[key].as_str().unwrap_or_default()
}

fn tier(pet: &Value) -> &str {
    match text(pet, "tier") {
        tier if text(pet, "heldItem") == "PET_ITEM_TIER_BOOST" => boosted(text(pet, "type"), tier),
        tier => tier,
    }
}

fn level_and_last(pet: &Value) -> (u64, u64) {
    pet_level(text(pet, "type"), tier(pet), experience(&pet["exp"]))
}

fn pet_answer(
    profile: &MemberProfile,
    typed: Option<&str>,
    names: Option<&HashMap<String, String>>,
) -> Answer {
    let (player, name) = (&profile.player, &profile.profile);
    let pets = profile.member["pets_data"]["pets"].as_array();
    let pets = pets.map_or(&[][..], Vec::as_slice);
    let (found, missing) = match typed {
        Some(typed) => (named(pets, typed), "pet with that name"),
        None => (pets.iter().find(|pet| pet["active"] == true), "pet out"),
    };
    let Some(pet) = found else {
        return Ok(format!("{player} ({name}) has no {missing}."));
    };
    let out = if pet["active"] == true { " out" } else { "" };
    let (level, last) = level_and_last(pet);
    let shown: Vec<String> = std::iter::once(thousands(level.min(last)))
        .chain(
            [tier(pet), text(pet, "type")]
                .into_iter()
                .filter_map(item_names::from_id),
        )
        .collect();
    let mut line = format!(
        "{} ({name}) has a level {}{out}{}",
        bold(player),
        bold(shown.join(" ")),
        with_overflow(level, last)
    );
    if let Some(item) = names.and_then(|names| names.get(text(pet, "heldItem"))) {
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
