// The amount of one item in a player's sacks.
use serde_json::{Value, json};

use super::bestiary::answered;
use super::fun::steve_types;
use super::live_answers::told;
use super::lookups::{answers, prefix_from};
use super::market_prices::recorded;
use super::skyblock_lookups::{HYPIXEL_MEMBER_PROFILES, apple_with};
use super::*;

// Written by hand, as the API adapter gives the list to the core. The IDs and the names are the
// ones of Hypixel's /v2/resources/skyblock/items.
const ITEMS: &str = r#"[
    ["APPLE", "Apple"],
    ["CLAY_BALL", "Clay"],
    ["COAL", "Coal"],
    ["DARK_CLAYMORE", "Dark Claymore"],
    ["ENCHANTED_CARROT_ON_A_STICK", "Enchanted Carrot on a Stick"],
    ["ENCHANTED_CARROT_STICK", "Enchanted Carrot on a Stick"],
    ["ENCHANTED_GOLD", "Enchanted Gold"],
    ["ENCHANTED_MITHRIL", "Enchanted Mithril"],
    ["GOLD_INGOT", "Gold Ingot"],
    ["INK_SACK:4", "Lapis Lazuli"],
    ["LAPIS_CRYSTAL", "Lapis Crystal"],
    ["MITHRIL_ORE", "Mithril"],
    ["SAND:1", "Red Sand"]
]"#;

const UNKNOWN: &str = "No item has that name. Check the spelling.";

pub(super) fn items() -> Event {
    fetched(Fetch::ItemNames, ITEMS)
}

// PolarBlunk's Apple profile with these amounts by item ID in the sacks.
pub(super) fn profile(amounts: Value) -> String {
    apple_with(|member| member["inventory"]["sacks_counts"] = amounts)
}

// The line in the game and the text in the bridge channel, which are the same for a command from
// the game and from Discord.
fn shown(command: &str, profiles: &str) -> (String, String) {
    let [in_game, on_discord] = [steve_types(command), prefix_from(7, command)].map(|event| {
        let (mut core, now) = settled_core_with(knows_steve());
        let (actions, _) = answered(&mut core, event, now, profiles, items);
        let (line, post) = told(shown_over_time(&mut core, actions, now));
        (line.strip_prefix("gc ").expect(&line).into(), post)
    });
    assert_eq!(in_game, on_discord);
    in_game
}

fn filled() -> String {
    profile(json!({
        "MITHRIL_ORE": 1_204_331,
        "ENCHANTED_MITHRIL": 512,
        "INK_SACK:4": 7,
        "APPLE": 64,
        "COAL": 0,
    }))
}

#[test]
fn an_item_in_the_sacks_shows_its_amount() {
    for name in ["sack", "sacks"] {
        for (item, game, discord) in [
            (
                "Mithril",
                "PolarBlunk (Apple) has 1,204,331 Mithril in sacks.",
                "**PolarBlunk** (Apple) has **1,204,331** Mithril in sacks.",
            ),
            (
                "enchanted mithril",
                "PolarBlunk (Apple) has 512 Enchanted Mithril in sacks.",
                "**PolarBlunk** (Apple) has **512** Enchanted Mithril in sacks.",
            ),
            (
                "lapis lazuli",
                "PolarBlunk (Apple) has 7 Lapis Lazuli in sacks.",
                "**PolarBlunk** (Apple) has **7** Lapis Lazuli in sacks.",
            ),
        ] {
            let (line, post) = shown(&format!("!{name} PolarBlunk {item}"), &filled());
            assert_eq!((line.as_str(), post.as_str()), (game, discord));
        }
    }
}

#[test]
fn a_joined_word_the_starts_of_words_or_a_small_typo_finds_the_item() {
    for (typed, expected) in [
        (
            "ench mith",
            "PolarBlunk (Apple) has 512 Enchanted Mithril in sacks.",
        ),
        (
            "enchantedmithril",
            "PolarBlunk (Apple) has 512 Enchanted Mithril in sacks.",
        ),
        (
            "mithirl",
            "PolarBlunk (Apple) has 1,204,331 Mithril in sacks.",
        ),
        (
            "MITHRIL ....",
            "PolarBlunk (Apple) has 1,204,331 Mithril in sacks.",
        ),
        ("lapis", "PolarBlunk (Apple) has 7 Lapis Lazuli in sacks."),
        // The name of a profile is an item here.
        ("apple", "PolarBlunk (Apple) has 64 Apple in sacks."),
    ] {
        let (line, _) = shown(&format!("!sack PolarBlunk {typed}"), &filled());
        assert_eq!(line, expected, "{typed}");
    }
}

// Of the whole list, Lapis Crystal is the best match for "lapis", and Dark Claymore for "claym",
// which is Clay only with a typo.
#[test]
fn an_unclear_name_means_an_item_that_the_sacks_list_before_any_other_item() {
    for (typed, sacks, expected) in [
        (
            "lapis",
            json!({"INK_SACK:4": 7}),
            "PolarBlunk (Apple) has 7 Lapis Lazuli in sacks.",
        ),
        (
            "claym",
            json!({"CLAY_BALL": 9}),
            "PolarBlunk (Apple) has 9 Clay in sacks.",
        ),
        (
            "lapis",
            json!({"INK_SACK:4": 0}),
            "PolarBlunk (Apple) has no Lapis Lazuli in sacks.",
        ),
    ] {
        let (line, _) = shown(&format!("!sack PolarBlunk {typed}"), &profile(sacks));
        assert_eq!(line, expected, "{typed}");
    }
}

// Both names have two words, and Enchanted Gold comes first in the alphabet.
#[test]
fn of_the_items_in_the_sacks_one_whose_name_starts_with_the_typed_word_comes_first() {
    for enchanted in [0, 64] {
        let sacks = json!({"GOLD_INGOT": 5000, "ENCHANTED_GOLD": enchanted});
        let (line, _) = shown("!sack PolarBlunk gold", &profile(sacks));
        assert_eq!(line, "PolarBlunk (Apple) has 5,000 Gold Ingot in sacks.");
    }
    let sacks = json!({"ENCHANTED_GOLD": 64});
    let (line, _) = shown("!sack PolarBlunk gold", &profile(sacks));
    assert_eq!(line, "PolarBlunk (Apple) has 64 Enchanted Gold in sacks.");
}

#[test]
fn an_unclear_name_that_no_item_in_the_sacks_matches_means_the_best_match_of_all_items() {
    for (typed, sacks, expected) in [
        (
            "lapis",
            json!({"MITHRIL_ORE": 5}),
            "PolarBlunk (Apple) has no Lapis Crystal in sacks.",
        ),
        (
            "lapis",
            json!({}),
            "PolarBlunk (Apple) has no Lapis Crystal in sacks.",
        ),
        (
            "lapis crystl",
            json!({"INK_SACK:4": 7}),
            "PolarBlunk (Apple) has no Lapis Crystal in sacks.",
        ),
    ] {
        let (line, _) = shown(&format!("!sack PolarBlunk {typed}"), &profile(sacks));
        assert_eq!(line, expected, "{typed}");
    }
}

#[test]
fn the_exact_name_of_an_item_means_that_item_whatever_the_sacks_hold() {
    for (typed, expected) in [
        (
            "lapis crystal",
            "PolarBlunk (Apple) has no Lapis Crystal in sacks.",
        ),
        ("mithril", "PolarBlunk (Apple) has no Mithril in sacks."),
    ] {
        let sacks = json!({"INK_SACK:4": 7, "ENCHANTED_MITHRIL": 512});
        let (line, _) = shown(&format!("!sack PolarBlunk {typed}"), &profile(sacks));
        assert_eq!(line, expected, "{typed}");
    }
}

#[test]
fn an_item_that_the_sacks_do_not_list_or_list_as_zero_counts_as_none() {
    for (item, none) in [
        ("red sand", "PolarBlunk (Apple) has no Red Sand in sacks."),
        ("coal", "PolarBlunk (Apple) has no Coal in sacks."),
    ] {
        let (line, post) = shown(&format!("!sack PolarBlunk {item}"), &filled());
        assert_eq!([line.as_str(), post.as_str()], [none, none]);
    }
    let (line, _) = shown("!sack PolarBlunk mithril", &profile(json!({})));
    assert_eq!(line, "PolarBlunk (Apple) has no Mithril in sacks.");
}

#[test]
fn two_ids_with_one_name_count_together() {
    let profiles = profile(json!({
        "ENCHANTED_CARROT_ON_A_STICK": 2,
        "ENCHANTED_CARROT_STICK": 3,
    }));
    let (line, _) = shown("!sack PolarBlunk enchanted carrot on a stick", &profiles);
    assert_eq!(
        line,
        "PolarBlunk (Apple) has 5 Enchanted Carrot on a Stick in sacks."
    );
}

#[test]
fn a_text_without_an_item_does_not_come_back() {
    for typed in ["xyzzy plugh", "x7f", "MITHRIL_ORE-4"] {
        let (line, post) = shown(&format!("!sack PolarBlunk {typed}"), &filled());
        assert_eq!(
            [line.as_str(), post.as_str()],
            [UNKNOWN, UNKNOWN],
            "{typed}"
        );
    }
}

// The recorded profile has no `sacks_counts`.
#[test]
fn a_profile_without_sack_counts_gets_a_reply_that_the_inventory_api_is_off() {
    let hidden = "PolarBlunk turned off the Inventory API on Apple.";
    let (line, post) = shown("!sack PolarBlunk mithril", HYPIXEL_MEMBER_PROFILES);
    assert_eq!([line.as_str(), post.as_str()], [hidden, hidden]);
}

#[test]
fn without_a_player_and_an_item_the_answer_says_what_to_name() {
    for prefix in ["!", "?"] {
        for command in [
            "sack",
            "sacks",
            "sack PolarBlunk",
            "sack PolarBlunk ....",
            "sack mithril",
        ] {
            for event in [steve_types, |typed: &str| prefix_from(7, typed)] {
                let settings = settings().with_command_prefix(prefix.into());
                let (mut core, now) = settled_core_with((settings, knows_steve()));
                let event = event(&format!("{prefix}{command}"));
                let (actions, requests) = answered(&mut core, event, now, "", items);
                assert_eq!(requests, []);
                let hint = format!(
                    "Name a player and an item, for example {prefix}sack PolarBlunk Mithril."
                );
                assert_eq!(answers(&mut core, actions, now), [gc(&hint)], "{command}");
            }
        }
    }
}

#[test]
fn without_the_list_of_items_the_answer_says_so() {
    let (mut core, now) = settled_core_with(knows_steve());
    let down = || fetched_with_limit(Fetch::ItemNames, 503, "<html>", None);
    let event = steve_types("!sack PolarBlunk mithril");
    let (actions, requests) = answered(&mut core, event, now, &filled(), down);
    assert_eq!(requests, [Fetch::ItemNames]);
    let text = "The Hypixel API is not available. Try again later.";
    assert_eq!(answers(&mut core, actions, now), [gc(text)]);
}

#[test]
fn a_sack_and_a_price_share_one_read_of_the_items() {
    let (mut core, now) = settled_core_with(knows_steve());
    let event = steve_types("!sack PolarBlunk mithril");
    let (_, requests) = answered(&mut core, event, now, &filled(), items);
    assert_eq!(requests.first(), Some(&Fetch::ItemNames));
    let actions = core.handle(steve_types("!bz coal"), now);
    assert!(!actions.contains(&Action::Fetch(Fetch::ItemNames)));
    assert!(actions.contains(&Action::Fetch(Fetch::Bazaar)));

    let (mut core, now) = settled_core_with(knows_steve());
    core.handle(steve_types("!bz booster cookie"), now);
    core.handle(recorded(&Fetch::ItemNames), now);
    let actions = core.handle(steve_types("!sack PolarBlunk dirt"), now);
    assert!(!actions.contains(&Action::Fetch(Fetch::ItemNames)));
}

#[test]
fn without_an_api_key_no_request_goes_out() {
    let (mut core, now) = settled_core_with((settings().with_lookups(false), knows_steve()));
    let command = steve_types("!sack PolarBlunk mithril");
    let (actions, requests) = answered(&mut core, command, now, "", items);
    assert_eq!(requests, []);
    let text = "Lookups need a Hypixel key. Ask an admin to set one.";
    assert_eq!(answers(&mut core, actions, now), [gc(text)]);
}
