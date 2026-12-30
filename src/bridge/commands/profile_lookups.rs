use std::time::Instant;

use super::run::without_signs;
use super::{
    Argument, CORRECTION_COOLDOWN, Category, Definition, Invocation, Kind, Level, OPTIONAL_PLAYER,
    Run,
};
use crate::bridge::bold::bold;
use crate::bridge::{Action, Core};

// The names that Hypixel gives to profiles, from the SkyBlock wiki.
const PROFILE_NAMES: [&str; 21] = [
    "Apple",
    "Banana",
    "Blueberry",
    "Coconut",
    "Cucumber",
    "Grapes",
    "Kiwi",
    "Lemon",
    "Lime",
    "Mango",
    "Orange",
    "Papaya",
    "Peach",
    "Pear",
    "Pineapple",
    "Pomegranate",
    "Raspberry",
    "Strawberry",
    "Tomato",
    "Watermelon",
    "Zucchini",
];

pub(super) const PROFILE: Argument = Argument {
    name: "profile",
    description: "A profile, such as Apple",
    max_length: 16,
    required: false,
    kind: Kind::Word(&PROFILE_NAMES),
};

// Takes the first profile name out of the words, so that the arguments around it stay together. The
// first word is the player, who can have such a name too.
pub(super) fn take_profile(words: &mut Vec<&str>) -> Option<&'static str> {
    let (at, name) = (words.iter().enumerate().skip(1)).find_map(|(at, word)| {
        let word = without_signs(word);
        let name = (PROFILE_NAMES.into_iter()).find(|name| name.eq_ignore_ascii_case(word))?;
        Some((at, name))
    })?;
    words.remove(at);
    Some(name)
}

// A lookup of one profile. It takes a profile name, unless it sets `takes_profile` to false.
pub(super) const fn lookup(
    name: &'static str,
    aliases: &'static [&'static str],
    title: &'static str,
    description: &'static str,
    run: fn(&mut Core, Invocation, Instant) -> Vec<Action>,
) -> Definition {
    Definition {
        aliases,
        category: Some(Category::SkyBlock),
        arguments: &[OPTIONAL_PLAYER],
        takes_profile: true,
        ..Definition::new(
            name,
            title,
            description,
            Level::Everyone,
            CORRECTION_COOLDOWN,
            Run::Chat(run),
        )
    }
}

pub(super) fn listed(counts: &[(String, String)]) -> String {
    let items: Vec<String> = (counts.iter())
        .map(|(name, count)| format!("{name} {}", bold(count)))
        .collect();
    items.join(", ")
}
