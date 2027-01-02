// The lookups of Accessory Power, the highest damage, kills, the Mythological Ritual, gifts, and
// Fairy Souls. The profiles are written by hand.
use serde_json::{Value, json};

use super::answer_ages::polarblunk_profiles;
use super::fun::steve_types;
use super::skyblock_lookups::told_lookup;
use super::worst_name_profiles::asks;
use super::worst_names::{Asked, Row};
use super::*;

// The answer has the same line in the game and in a bridge channel, whoever asks.
pub(super) fn assert_answers(command: &str, member: &Value, expected: &str) {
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
fn ap_shows_the_accessory_power_the_selected_power_and_the_tuning() {
    let none = "PolarBlunk (Apple) has no Accessory Power.";
    for (storage, expected) in [
        (
            json!({"highest_magical_power": 1_412, "selected_power": "silky"}),
            "**PolarBlunk** (Apple) has **1,412** Accessory Power, power Silky.",
        ),
        (
            json!({"highest_magical_power": 87}),
            "**PolarBlunk** (Apple) has **87** Accessory Power.",
        ),
        // what the points give to each stat, with the most points first
        (
            json!({"highest_magical_power": 1_412, "selected_power": "silky", "tuning": {
                "highest_unlocked_slot": 2,
                "slot_0": {
                    "health": 1, "defense": 2, "walk_speed": 3, "strength": 90,
                    "critical_damage": 40, "critical_chance": 4, "attack_speed": 5,
                    "intelligence": 0,
                },
                "slot_1": {"purchase_ts": 1_600_000_000_000_u64},
            }}),
            "**PolarBlunk** (Apple) has **1,412** Accessory Power, power Silky, tuning +90 Strength, +40 Crit Damage, +1.5 Attack Speed, +0.8 Crit Chance, +4.5 Speed, +2 Defense, +5 Health.",
        ),
        (
            json!({"highest_magical_power": 87, "tuning": {"slot_0": {"intelligence": 8}}}),
            "**PolarBlunk** (Apple) has **87** Accessory Power, tuning +16 Intelligence.",
        ),
        (
            json!({"highest_magical_power": 87, "tuning": {"slot_0": {"health": 0}}}),
            "**PolarBlunk** (Apple) has **87** Accessory Power.",
        ),
        (json!({"selected_power": "silky"}), none),
        (json!({"highest_magical_power": 0}), none),
        (json!(null), none),
    ] {
        for command in ["ap", "mp"] {
            let member = json!({"accessory_bag_storage": storage});
            assert_answers(command, &member, expected);
        }
    }
    assert_answers("ap", &json!({}), none);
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
fn diana_shows_the_kills_of_the_elusive_mobs() {
    let burrows =
        json!({"burrows_dug_next": {"total": 30}, "burrows_chains_complete": {"total": 7}});
    for (mythos, kills, expected) in [
        // the keys with a level count too, and other mobs do not
        (
            burrows.clone(),
            json!({
                "minos_inquisitor": 10, "minos_inquisitor_750": 2, "minos_inquisitor_1250": 1,
                "king_minos_1750": 2, "manticore": 1, "sphinx": 4, "minos_champion": 50,
            }),
            "**PolarBlunk** (Apple) dug **30** burrows, finished **7** chains, and killed **13** Inquisitors, **2** King Minos, **1** Manticore, and **4** Sphinxes.",
        ),
        (
            burrows.clone(),
            json!({"minos_inquisitor": 1, "sphinx": 1, "manticore": 0}),
            "**PolarBlunk** (Apple) dug **30** burrows, finished **7** chains, and killed **1** Inquisitor and **1** Sphinx.",
        ),
        (
            burrows,
            json!({"minos_champion": 50}),
            "**PolarBlunk** (Apple) dug **30** burrows and finished **7** chains.",
        ),
        // the burrows of another player
        (
            json!(null),
            json!({"manticore": 2}),
            "**PolarBlunk** (Apple) dug **0** burrows, finished **0** chains, and killed **2** Manticores.",
        ),
    ] {
        let member = json!({"player_stats": {"mythos": mythos, "kills": kills}});
        assert_answers("diana", &member, expected);
    }
}

#[test]
fn gifts_shows_the_given_and_the_received_gifts() {
    let none = "PolarBlunk (Apple) has given and received no gifts.";
    for (gifts, expected) in [
        (
            json!({"total_given": 12_400.0, "total_received": 3_100.0}),
            "**PolarBlunk** (Apple) has given **12,400** gifts and received **3,100**.",
        ),
        (
            json!({"total_given": 1}),
            "**PolarBlunk** (Apple) has given **1** gift and received **0**.",
        ),
        (
            json!({"total_received": 2}),
            "**PolarBlunk** (Apple) has given **0** gifts and received **2**.",
        ),
        (json!({"total_given": 0, "total_received": 0}), none),
        (json!(null), none),
    ] {
        let member = json!({"player_stats": {"gifts": gifts}});
        assert_answers("gifts", &member, expected);
    }
    assert_answers("gifts", &json!({}), none);
}

#[test]
fn fairysouls_shows_the_count_or_says_that_there_are_none() {
    let none = "PolarBlunk (Apple) has found no Fairy Souls.";
    for (member, expected) in [
        (
            json!({"fairy_soul": {"total_collected": 240}}),
            "**PolarBlunk** (Apple) has found **240** Fairy Souls.",
        ),
        (
            json!({"fairy_soul": {"total_collected": 1}}),
            "**PolarBlunk** (Apple) has found **1** Fairy Soul.",
        ),
        (json!({"fairy_soul": {"total_collected": 0}}), none),
        (json!({"fairy_soul": {}}), none),
        (json!({}), none),
    ] {
        for command in ["fairysouls", "fairysoul"] {
            assert_answers(command, &member, expected);
        }
    }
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
            "**PolarBlunk** (Apple) killed **2,400,000** mobs, top kills Zealot Enderman 310,000, Enderman 120,000, Ghast 80,000.",
        ),
        // more than five mobs
        (
            json!({
                "total": 28, "unknown": 7, "bat": 1, "cow": 2, "pig": 3, "rat_1": 2, "rat_2": 2,
                "spider": 5, "wolf": 6, "zombie": 0,
            }),
            "**PolarBlunk** (Apple) killed **28** mobs, top kills Wolf 6, Spider 5, Rat 4, Pig 3, Cow 2.",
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
        "**PolarBlunk** (Apple) killed **1,500** mobs, top kills The First Mob With a Very Long Name 500, The Second Mob With a Very Long Name 400, The Third Mob With a Very Long Name 300.",
    );
}

fn asks_with_longest_values(player: &str, command: &str) -> Asked {
    let member = json!({
        "accessory_bag_storage": {"highest_magical_power": 9_999, "selected_power": "sanguisuge", "tuning": {"slot_0": {
            "health": 51, "defense": 51, "walk_speed": 51, "strength": 51,
            "critical_damage": 51, "critical_chance": 51, "attack_speed": 51, "intelligence": 51,
        }}},
        "fairy_soul": {"total_collected": 9_999_999},
        "player_stats": {
            "gifts": {"total_given": 9_999_999, "total_received": 9_999_999},
            "highest_damage": 999_900_000_000_u64,
            "highest_critical_damage": 999_900_000_000_u64,
            "kills": {
                "total": 99_999_999,
                "charging_mushroom_cow": 9_999_999,
                "voidling_extremist": 9_999_999,
                "gaia_construct": 9_999_999,
                "wither_skeleton_70": 9_999_999,
                "zealot_bruiser_100": 9_999_999,
                "minos_inquisitor": 999_999,
                "king_minos": 999_999,
                "manticore": 999_999,
                "sphinx": 999_999,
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
        "ap",
        |player| asks_with_longest_values(player, "!ap"),
        &[
            "{player} (Pomegranate) has 9,999 Accessory Power, power Sanguisuge, tuning +255 Health, +51 Defense, +76.5 Speed, +51 Strength, +51 Crit Damage, +10.2 Crit Chance, +15.3 Attack Speed, +102 Intelligence.",
        ],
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
            "{player} (Pomegranate) killed 99,999,999 mobs, top kills Charging Mushroom Cow 9,999,999, Gaia Construct 9,999,999, Voidling Extremist 9,999,999, Wither Skeleton 9,999,999, Zealot Bruiser 9,999,999.",
        ],
    ),
    (
        "diana",
        |player| asks_with_longest_values(player, "!diana"),
        &[
            "{player} (Pomegranate) dug 9,999,999 burrows, finished 9,999,999 chains, and killed 999,999 Inquisitors, 999,999 King Minos, 999,999 Manticores, and 999,999 Sphinxes.",
        ],
    ),
    (
        "gifts",
        |player| asks_with_longest_values(player, "!gifts"),
        &["{player} (Pomegranate) has given 9,999,999 gifts and received 9,999,999."],
    ),
    (
        "fairysouls",
        |player| asks_with_longest_values(player, "!fairysouls"),
        &["{player} (Pomegranate) has found 9,999,999 Fairy Souls."],
    ),
];
