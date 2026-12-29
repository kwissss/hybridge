// The amount and the tier of one collection.
use serde_json::{Value, json};

use super::bestiary::answered;
use super::fun::steve_types;
use super::live_answers::told;
use super::lookups::{answers, prefix_from};
use super::skyblock_lookups::{HYPIXEL_MEMBER_PROFILES, apple_with, matches};
use super::*;
use crate::api::price_tables;

// Recorded from Hypixel's /v2/resources/skyblock/collections on 2026-12-28, with a few of its
// collections and without what each tier unlocks.
const COLLECTIONS: &str = include_str!("fixtures/collections.json");

// These tests use settled_core_with.
const READ: &str = "Read from Hypixel <t:1700000003:R>.";
// The pattern from formats_default.json of shrimple-guild/pridge at commit 480d447.
const PRIDGE_NEXT_TIER: &str = r"^(.+) data for (.+) \((.+)\): (.+)\/(.+) \((.+)\/(.+)\)$";

pub(super) const UNKNOWN: &str = "No collection has that name. Check the spelling.";

// The list as the API adapter gives it to the core.
pub(super) fn collections() -> Event {
    let table = price_tables::table(&Fetch::Collections, COLLECTIONS).unwrap_or_default();
    fetched(Fetch::Collections, &table)
}

// PolarBlunk's Apple profile with these amounts by item ID.
pub(super) fn profile(amounts: Value) -> String {
    apple_with(|member| member["collection"] = amounts)
}

// The line in the game and the text in the bridge channel, which are the same for a command from
// the game and from Discord.
fn shown(command: &str, profiles: &str) -> (String, String) {
    let [in_game, on_discord] = [steve_types(command), prefix_from(7, command)].map(|event| {
        let (mut core, now) = settled_core_with(knows_steve());
        let (actions, _) = answered(&mut core, event, now, profiles, collections);
        let (line, post) = told(shown_over_time(&mut core, actions, now));
        (line.strip_prefix("gc ").expect(&line).into(), post)
    });
    assert_eq!(in_game, on_discord);
    in_game
}

#[test]
fn a_collection_with_a_next_tier_takes_the_shape_of_pridge_and_a_full_one_shows_its_amount() {
    for (item, id, amount, game, discord, has_next_tier) in [
        (
            "Lotus",
            "LOTUS",
            239_447,
            "Lotus data for PolarBlunk (Apple): 10/11 (239,447/250,000)",
            "Lotus data for **PolarBlunk** (Apple): **10**/11 (**239,447**/250,000)",
            true,
        ),
        (
            "mithril",
            "MITHRIL_ORE",
            6_075_164,
            "PolarBlunk (Apple) has 6,075,164 Mithril.",
            "**PolarBlunk** (Apple) has **6,075,164** Mithril.",
            false,
        ),
        (
            "lotus",
            "LOTUS",
            249_999,
            "Lotus data for PolarBlunk (Apple): 10/11 (249,999/250,000)",
            "Lotus data for **PolarBlunk** (Apple): **10**/11 (**249,999**/250,000)",
            true,
        ),
        (
            "lotus",
            "LOTUS",
            250_000,
            "PolarBlunk (Apple) has 250,000 Lotus.",
            "**PolarBlunk** (Apple) has **250,000** Lotus.",
            false,
        ),
    ] {
        for name in ["collection", "coll"] {
            let command = format!("!{name} PolarBlunk {item}");
            let (line, post) = shown(&command, &profile(json!({ id: amount })));
            let discord = format!("{discord}\n-# {READ}");
            assert_eq!((line.as_str(), post.as_str()), (game, discord.as_str()));
            assert_eq!(matches(PRIDGE_NEXT_TIER, &line), has_next_tier, "{line}");
            assert_eq!(line.contains(": "), has_next_tier, "{line}");
        }
    }
}

#[test]
fn a_collection_that_was_never_started_shows_as_zero() {
    let (line, _) = shown("!coll PolarBlunk mithril", &profile(json!({ "LOTUS": 5 })));
    assert_eq!(line, "Mithril data for PolarBlunk (Apple): 0/9 (0/50)");
    assert!(matches(PRIDGE_NEXT_TIER, &line), "{line}");
}

#[test]
fn a_joined_word_the_starts_of_words_or_a_small_typo_finds_the_collection() {
    let profiles = profile(json!({ "SAND": 60, "SAND:1": 700, "INK_SACK:3": 80 }));
    for (typed, start) in [
        ("sand", "Sand data for PolarBlunk (Apple): 1/9 (60/"),
        (
            "red sand",
            "Red Sand data for PolarBlunk (Apple): 2/8 (700/",
        ),
        ("redsand", "Red Sand data for "),
        ("REDSAND ....", "Red Sand data for "),
        ("cocoa", "Cocoa Beans data for PolarBlunk (Apple): 1/9 (80/"),
        ("half eaten carrot", "Half-Eaten Carrot data for "),
        ("mithirl", "Mithril data for "),
    ] {
        let (line, _) = shown(&format!("!coll PolarBlunk {typed}"), &profiles);
        assert!(line.starts_with(start), "{typed}: {line}");
    }
}

#[test]
fn a_text_without_a_collection_does_not_come_back() {
    // The short names of items do not count.
    for typed in ["xyzzy plugh", "x7f", "hype"] {
        let command = format!("!coll PolarBlunk {typed}");
        let (line, post) = shown(&command, &profile(json!({ "LOTUS": 5 })));
        assert_eq!([line.as_str(), post.as_str()], [UNKNOWN, UNKNOWN]);
    }
}

#[test]
fn without_a_player_and_an_item_the_answer_says_what_to_name() {
    for prefix in ["!", "?"] {
        for command in [
            "collection",
            "coll",
            "coll PolarBlunk",
            "coll PolarBlunk ....",
            "coll mithril",
        ] {
            for event in [steve_types, |typed: &str| prefix_from(7, typed)] {
                let settings = settings().with_command_prefix(prefix.into());
                let (mut core, now) = settled_core_with((settings, knows_steve()));
                let event = event(&format!("{prefix}{command}"));
                let (actions, requests) = answered(&mut core, event, now, "", collections);
                assert_eq!(requests, []);
                let hint = format!(
                    "Name a player and a collection, for example {prefix}collection PolarBlunk \
                     Mithril."
                );
                assert_eq!(answers(&mut core, actions, now), [gc(&hint)], "{command}");
            }
        }
    }
}

#[test]
fn a_hidden_collections_api_gets_a_reply_that_says_so() {
    let hidden = "PolarBlunk turned off the Collections API on Apple.";
    let (line, post) = shown("!coll PolarBlunk mithril", HYPIXEL_MEMBER_PROFILES);
    let with_age = format!("{hidden}\n-# {READ}");
    assert_eq!([line.as_str(), post.as_str()], [hidden, &with_age]);
}

// PolarBlunk's Apple profile with 120,000 Lotus, and these other members.
fn co_op(others: &[(PlayerUuid, Value)]) -> String {
    let mut body: Value = serde_json::from_str(&profile(json!({ "LOTUS": 120_000 }))).unwrap();
    for (uuid, member) in others {
        body["profiles"][1]["members"][uuid.as_str()] = member.clone();
    }
    body.to_string()
}

#[test]
fn a_co_op_has_a_shared_tier_and_shows_the_players_own_amount_and_the_total() {
    let alex = json!({ "collection": { "LOTUS": 100_000, "MITHRIL_ORE": 70, "SAND:1": 100_000 } });
    // A member who left the co-op.
    let left = json!({
        "collection": { "LOTUS": 19_447 },
        "profile": { "deletion_notice": { "timestamp": 1 } },
    });
    let profiles = co_op(&[(ALEX, alex), (BOB, left)]);
    for (item, game, discord) in [
        (
            "lotus",
            "Lotus data for PolarBlunk (Apple): 10/11 (120,000/250,000)",
            "Lotus data for **PolarBlunk** (Apple): **10**/11 (**120,000**/250,000)\n\
             -# 239,447 with the co-op",
        ),
        (
            "mithril",
            "Mithril data for PolarBlunk (Apple): 1/9 (0/250)",
            "Mithril data for **PolarBlunk** (Apple): **1**/9 (**0**/250)\n\
             -# 70 with the co-op",
        ),
        (
            "red sand",
            "PolarBlunk (Apple) has 0 Red Sand.",
            "**PolarBlunk** (Apple) has **0** Red Sand.\n\
             -# 100,000 with the co-op",
        ),
    ] {
        let (line, post) = shown(&format!("!coll PolarBlunk {item}"), &profiles);
        let discord = format!("{discord}. {READ}");
        assert_eq!([line.as_str(), post.as_str()], [game, &discord]);
    }
}

// Hypixel's numbers of these tiers can be above the last one, and an entry with -1 is no tier.
#[test]
fn a_co_op_with_a_member_without_collections_takes_the_unlocked_tier_and_shows_no_total() {
    let alex = json!({ "collection": { "LOTUS": 100_000, "MITHRIL_ORE": 70 } });
    let without = json!({
        "player_data": { "unlocked_coll_tiers": [
            "MITHRIL_ORE_-1", "MITHRIL_ORE_1", "MITHRIL_ORE_2", "SAND:1_12", "LOTUS_3",
        ] },
    });
    let mut profiles: Value =
        serde_json::from_str(&co_op(&[(ALEX, alex), (BOB, without)])).unwrap();
    profiles["profiles"][1]["members"][POLARBLUNK.as_str()]["player_data"]["unlocked_coll_tiers"] =
        json!(["SAND_2"]);
    let profiles = profiles.to_string();
    for (item, game, discord) in [
        (
            "lotus",
            "Lotus data for PolarBlunk (Apple): 10/11 (120,000/250,000)",
            "Lotus data for **PolarBlunk** (Apple): **10**/11 (**120,000**/250,000)",
        ),
        (
            "mithril",
            "Mithril data for PolarBlunk (Apple): 2/9 (0/2,500)",
            "Mithril data for **PolarBlunk** (Apple): **2**/9 (**0**/2,500)",
        ),
        (
            "sand",
            "Sand data for PolarBlunk (Apple): 2/9 (0/250)",
            "Sand data for **PolarBlunk** (Apple): **2**/9 (**0**/250)",
        ),
        (
            "red sand",
            "PolarBlunk (Apple) has 0 Red Sand.",
            "**PolarBlunk** (Apple) has **0** Red Sand.",
        ),
    ] {
        let (line, post) = shown(&format!("!coll PolarBlunk {item}"), &profiles);
        let discord = format!("{discord}\n-# {READ}");
        assert_eq!([line.as_str(), post.as_str()], [game, &discord]);
    }
}
