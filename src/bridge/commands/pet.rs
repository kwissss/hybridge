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
use crate::bridge::item_search::Words;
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

// The names beside LONG_PETS that a part of a name would take for another pet: a Wolf is no Grandma
// Wolf, and the "gold" of a Gold Golem starts Golden Dragon. The start of the first word can also
// start another pet, such as "fr" of a Frost Wisp and a Frog.
const WHOLE_NAMES: [&str; 14] = [
    "COPPER_GOLEM",
    "DROPLET_WISP",
    "FROST_WISP",
    "GLACIAL_WISP",
    "GOLD_GOLEM",
    "GRANDMA_WOLF",
    "HORSE",
    "PIG",
    "PRECURSOR_DRONE",
    "RIFT_FERRET",
    "SKELETON",
    "SUBZERO_WISP",
    "T_REX",
    "WOLF",
];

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

// How well the typed name fits the kind of a pet, or None for another one. A whole name comes first,
// and then a name that starts with the typed word. When the text names a pet as a whole, a part of
// another name does not count.
fn fit(kind: &str, typed: &str, names_a_pet: bool) -> Option<(bool, bool)> {
    let name = item_names::pet_name(kind);
    let (words, name_words) = (Words::of(typed), Words::of(&name));
    let is_whole = letters(&name) == letters(typed);
    // The ID can differ from the name, as TYRANNOSAURUS does from T-Rex.
    let fits = is_whole
        || letters(kind) == letters(typed)
        || (!names_a_pet && !words.is_empty() && words.start(&name_words));
    fits.then(|| (is_whole, words.leads(&name_words)))
}

// The pet of the longest start of the words that finds one. The rest can be a text against
// Hypixel's repeat filter.
fn named<'a>(pets: &'a [Value], typed: &str) -> Option<&'a Value> {
    let words: Vec<&str> = typed.split_whitespace().collect();
    // The whole name of a pet finds no other one, so a Skeleton is no Skeleton Horse.
    let whole = letters(typed);
    let listed = || item_names::LONG_PETS.iter().chain(&WHOLE_NAMES);
    let known = listed()
        .map(|pet| letters(pet))
        .filter(|pet| whole.starts_with(pet))
        .map(|pet| pet.len())
        .max()
        .unwrap_or(0);
    let start = |count: usize| words[..count].join(" ");
    // A word that goes on with the name of a pet is no text against the filter, so "ender drag" is
    // no Enderman.
    let shortest = (1..=words.len())
        .rev()
        .find(|count| {
            let typed = Words::of(&start(*count));
            listed().any(|pet| typed.start(&Words::of(pet)))
        })
        .unwrap_or(1);
    (shortest..=words.len()).rev().find_map(|count| {
        let typed = start(count);
        let length = letters(&typed).len();
        if length < known {
            return None;
        }
        (pets.iter())
            .filter_map(|pet| Some((fit(text(pet, "type"), &typed, length == known)?, pet)))
            .max_by_key(|(fit, pet)| {
                let (level, last) = level_and_last(pet);
                let level = level.min(last);
                (*fit, level, rarity(tier(pet)), experience(&pet["exp"]))
            })
            .map(|(_, pet)| pet)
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
        .chain(item_names::from_id(tier(pet)))
        .chain([item_names::pet_name(text(pet, "type"))])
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
