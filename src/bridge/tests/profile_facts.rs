// The lookups of Magical Power, the highest damage, kills, and the Mythological Ritual. The profiles
// are written by hand.
use serde_json::{Value, json};

use super::answer_ages::polarblunk_profiles;
use super::fun::steve_types;
use super::skyblock_lookups::told_lookup;
use super::worst_name_profiles::asks;
use super::worst_names::{Asked, Row};
use super::*;

// The answer has the same line in the game and in a bridge channel, whoever asks.
fn assert_answers(command: &str, member: &Value, expected: &str) {
    let typed = format!("!{command} PolarBlunk");
    for asks in [steve_types(&typed), discord("Alice", &typed)] {
        let (mut core, now) = ready_core_with(knows_steve());
        let profiles = polarblunk_profiles(member.clone());
        let (line, post) = told_lookup(&mut core, asks, &profiles, now);
        assert_eq!(post, expected, "{member}");
        assert_eq!(line, format!("gc {}", expected.replace("**", "")));
    }
}

#[test]
fn mp_shows_the_magical_power_and_the_selected_power() {
    let none = "PolarBlunk (Apple) has no Magical Power.";
    for (storage, expected) in [
        (
            json!({"highest_magical_power": 1_412, "selected_power": "silky"}),
            "**PolarBlunk** (Apple) has **1,412** Magical Power, with the power Silky.",
        ),
        (
            json!({"highest_magical_power": 87}),
            "**PolarBlunk** (Apple) has **87** Magical Power.",
        ),
        (json!({"selected_power": "silky"}), none),
        (json!({"highest_magical_power": 0}), none),
        (json!(null), none),
    ] {
        assert_answers("mp", &json!({"accessory_bag_storage": storage}), expected);
    }
    assert_answers("mp", &json!({}), none);
}

#[test]
fn damage_shows_the_highest_hit_and_the_highest_critical_hit() {
    let none = "No damage found for PolarBlunk (Apple).";
    for (stats, expected) in [
        (
            json!({"highest_damage": 1_200_000_000.0, "highest_critical_damage": 3_400_000_000.0}),
            "**PolarBlunk** (Apple) dealt **1.2B** as the highest hit, **3.4B** as the highest critical hit.",
        ),
        (
            json!({"highest_damage": 675.9}),
            "**PolarBlunk** (Apple) dealt **675** as the highest hit.",
        ),
        (
            json!({"highest_damage": 0, "highest_critical_damage": 33_600.5}),
            "**PolarBlunk** (Apple) dealt **33.6K** as the highest critical hit.",
        ),
        (json!({"highest_damage": 0.0}), none),
        (json!(null), none),
    ] {
        assert_answers("damage", &json!({"player_stats": stats}), expected);
    }
    assert_answers("damage", &json!({}), none);
}

#[test]
fn diana_shows_the_burrows_and_the_chains() {
    let none = "PolarBlunk (Apple) has dug no burrows.";
    for (mythos, expected) in [
        (
            json!({
                "burrows_dug_next": {"total": 12_400.0, "common": 400.0},
                "burrows_chains_complete": {"total": 3_100.0, "common": 100.0},
            }),
            "**PolarBlunk** (Apple) dug **12,400** burrows and finished **3,100** chains.",
        ),
        (
            json!({"burrows_dug_next": {"total": 1}, "burrows_chains_complete": {"total": 1}}),
            "**PolarBlunk** (Apple) dug **1** burrow and finished **1** chain.",
        ),
        (
            json!({"burrows_dug_next": {"total": 3}}),
            "**PolarBlunk** (Apple) dug **3** burrows and finished **0** chains.",
        ),
        (json!({"burrows_dug_next": {"total": 0}}), none),
        (json!({"kills": 5}), none),
        (json!(null), none),
    ] {
        assert_answers(
            "diana",
            &json!({"player_stats": {"mythos": mythos}}),
            expected,
        );
    }
    assert_answers("diana", &json!({}), none);
}

#[test]
fn kills_adds_up_the_levels_of_a_mob_and_shows_the_five_highest() {
    let none = "No kills found for PolarBlunk (Apple).";
    for (kills, expected) in [
        // a mob with a key of its own and two with a level, and one with only levels
        (
            json!({
                "total": 2_400_000.0,
                "enderman": 120_000.0,
                "zealot_enderman": 200_000.0,
                "zealot_enderman_55": 100_000.0,
                "zealot_enderman_60": 10_000.0,
                "ghast_17": 50_000.0,
                "ghast_85": 30_000.0,
            }),
            "**PolarBlunk** (Apple) killed **2,400,000** mobs, most of them Zealot Enderman 310,000, Enderman 120,000, Ghast 80,000.",
        ),
        // more than five mobs
        (
            json!({
                "total": 28, "unknown": 7, "bat": 1, "cow": 2, "pig": 3, "rat_1": 2, "rat_2": 2,
                "spider": 5, "wolf": 6, "zombie": 0,
            }),
            "**PolarBlunk** (Apple) killed **28** mobs, most of them Wolf 6, Spider 5, Rat 4, Pig 3, Cow 2.",
        ),
        // one kill
        (
            json!({"total": 1, "wolf": 1}),
            "**PolarBlunk** (Apple) killed **1** mob, Wolf 1.",
        ),
        // no named mob
        (
            json!({"total": 3, "unknown": 3}),
            "**PolarBlunk** (Apple) killed **3** mobs.",
        ),
        (json!({"total": 0}), none),
        (json!(null), none),
    ] {
        assert_answers(
            "kills",
            &json!({"player_stats": {"kills": kills}}),
            expected,
        );
    }
    assert_answers("kills", &json!({}), none);
}

// Hypixel sets no limit for the ID of a mob.
#[test]
fn kills_shows_only_the_mobs_that_fit_in_the_game() {
    let member = json!({"player_stats": {"kills": {
        "total": 1_500,
        "the_first_mob_with_a_very_long_name": 500,
        "the_second_mob_with_a_very_long_name": 400,
        "the_third_mob_with_a_very_long_name": 300,
        "the_fourth_mob_with_a_very_long_name": 200,
        "the_fifth_mob_with_a_very_long_name": 100,
    }}});
    assert_answers(
        "kills",
        &member,
        "**PolarBlunk** (Apple) killed **1,500** mobs, most of them The First Mob With a Very Long Name 500, The Second Mob With a Very Long Name 400, The Third Mob With a Very Long Name 300.",
    );
}

fn asks_with_longest_values(player: &str, command: &str) -> Asked {
    let member = json!({
        "accessory_bag_storage": {"highest_magical_power": 9_999, "selected_power": "sanguisuge"},
        "player_stats": {
            "highest_damage": 999_900_000_000_u64,
            "highest_critical_damage": 999_900_000_000_u64,
            "kills": {
                "total": 99_999_999,
                "charging_mushroom_cow": 9_999_999,
                "voidling_extremist": 9_999_999,
                "gaia_construct": 9_999_999,
                "wither_skeleton_70": 9_999_999,
                "zealot_bruiser_100": 9_999_999,
            },
            "mythos": {
                "burrows_dug_next": {"total": 9_999_999},
                "burrows_chains_complete": {"total": 9_999_999},
            },
        },
    });
    let profiles = polarblunk_profiles(member).replace("\"Apple\"", "\"Pomegranate\"");
    asks(
        player,
        command,
        vec![fetched(Fetch::Profiles(POLARBLUNK), &profiles)],
    )
}

pub(super) const FACT_ROWS: &[Row] = &[
    (
        "mp",
        |player| asks_with_longest_values(player, "!mp"),
        &["{player} (Pomegranate) has 9,999 Magical Power, with the power Sanguisuge."],
    ),
    (
        "damage",
        |player| asks_with_longest_values(player, "!damage"),
        &[
            "{player} (Pomegranate) dealt 999.9B as the highest hit, 999.9B as the highest critical hit.",
        ],
    ),
    (
        "kills",
        |player| asks_with_longest_values(player, "!kills"),
        &[
            "{player} (Pomegranate) killed 99,999,999 mobs, most of them Charging Mushroom Cow 9,999,999, Gaia Construct 9,999,999, Voidling Extremist 9,999,999, Wither Skeleton 9,999,999, Zealot Bruiser 9,999,999.",
        ],
    ),
    (
        "diana",
        |player| asks_with_longest_values(player, "!diana"),
        &["{player} (Pomegranate) dug 9,999,999 burrows and finished 9,999,999 chains."],
    ),
];
