// The lookups of the Chocolate Factory, Scathas, shards, the Rift, Tree Gifts, and dragons. The
// profiles are written by hand.
use serde_json::{Value, json};

use super::answer_ages::polarblunk_profiles;
use super::garden::garden_of;
use super::live_answers::from_both;
use super::skyblock_lookups::told_lookup;
use super::worst_name_profiles::{PROFILE_ID, asks, profiles};
use super::worst_names::{Asked, Row};
use super::*;

// The answer has the same line in the game and in a bridge channel, whoever asks.
fn assert_answers(command: &str, member: &Value, expected: &str) {
    for asks in from_both(&format!("!{command} PolarBlunk")) {
        let (mut core, now) = ready_core_with(knows_steve());
        let profiles = polarblunk_profiles(member.clone());
        let (line, post) = told_lookup(&mut core, asks, &profiles, now);
        assert_eq!(post, expected, "{member}");
        assert_eq!(line, format!("gc {}", expected.replace("**", "")));
    }
}

#[test]
fn chocolate_shows_the_factory_the_chocolate_and_the_different_rabbits() {
    let none = "PolarBlunk (Apple) has no Chocolate Factory.";
    for (easter, expected) in [
        // Beside the rabbits stand an object and a text.
        (
            json!({
                "chocolate_level": 5, "total_chocolate": 1_240_000_000_000_u64,
                "rabbits": {
                    "aaron": 3, "able": 1, "collected_eggs": {"lunch": 1}, "selected_faction": "x",
                },
            }),
            "**PolarBlunk** (Apple) Chocolate Factory **5**, **1.2T** chocolate in all, **2** different rabbits",
        ),
        (
            json!({"chocolate_level": 1, "total_chocolate": 950, "rabbits": {"able": 1}}),
            "**PolarBlunk** (Apple) Chocolate Factory **1**, **950** chocolate in all, **1** different rabbit",
        ),
        (
            json!({"chocolate_level": 1}),
            "**PolarBlunk** (Apple) Chocolate Factory **1**, **0** chocolate in all, **0** different rabbits",
        ),
        (json!({}), none),
        (json!(null), none),
    ] {
        assert_answers(
            "chocolate",
            &json!({"events": {"easter": easter}}),
            expected,
        );
    }
    assert_answers("chocolate", &json!({}), none);
}

#[test]
fn scatha_shows_the_kills_and_the_share_of_scathas() {
    let none = "PolarBlunk (Apple) has killed no Stoneworms and no Scathas.";
    for (kills, expected) in [
        // Another worm counts as another mob.
        (
            json!({"worm": 12, "worm_5": 400, "scatha_10": 98, "flaming_worm_50": 1_000, "pest_worm_1": 9}),
            "**PolarBlunk** (Apple) killed **412** Stoneworms and **98** Scathas, **19%** of them Scathas.",
        ),
        (
            json!({"worm_5": 1, "scatha_10": 1}),
            "**PolarBlunk** (Apple) killed **1** Stoneworm and **1** Scatha, **50%** of them Scathas.",
        ),
        (
            json!({"scatha": 2}),
            "**PolarBlunk** (Apple) killed **0** Stoneworms and **2** Scathas, **100%** of them Scathas.",
        ),
        (json!({"total": 5, "flaming_worm_50": 5}), none),
        (json!(null), none),
    ] {
        assert_answers(
            "scatha",
            &json!({"player_stats": {"kills": kills}}),
            expected,
        );
    }
    assert_answers("scatha", &json!({}), none);
}

#[test]
fn shards_shows_the_different_ones_the_attributes_and_the_fusions() {
    let none = "No shards found for PolarBlunk (Apple).";
    for (member, expected) in [
        (
            json!({
                "shards": {"owned": [{"type": "A"}, {"type": "B"}], "fused": 1_200},
                "attributes": {"stacks": {"a": 3, "b": 96, "c": 1}},
            }),
            "**PolarBlunk** (Apple) owns **2** different shards, has **3** attributes, and did **1,200** fusions.",
        ),
        (
            json!({
                "shards": {"owned": [{"type": "A"}], "fused": 1}, "attributes": {"stacks": {"a": 1}},
            }),
            "**PolarBlunk** (Apple) owns **1** different shard, has **1** attribute, and did **1** fusion.",
        ),
        // A player can have used up all their shards.
        (
            json!({"shards": {"owned": []}, "attributes": {"stacks": {"a": 1}}}),
            "**PolarBlunk** (Apple) owns **0** different shards, has **1** attribute, and did **0** fusions.",
        ),
        (json!({"shards": {"owned": []}}), none),
        (json!({}), none),
    ] {
        assert_answers("shards", &member, expected);
    }
}

#[test]
fn rift_shows_the_timecharms_the_enigma_souls_and_the_motes() {
    let member = json!({
        "rift": {
            "gallery": {"secured_trophies": [{"type": "a"}, {"type": "b"}]},
            "enigma": {"found_souls": ["a", "b", "c"]},
        },
        "player_stats": {"rift": {"lifetime_motes_earned": 3_400_000.5}},
    });
    assert_answers(
        "rift",
        &member,
        "**PolarBlunk** (Apple) has **2** of 8 Timecharms, **3** of 52 Enigma Souls, and earned **3.4M** Motes in all.",
    );
    assert_answers(
        "rift",
        &json!({"player_stats": {"rift": {"lifetime_motes_earned": 12}}}),
        "**PolarBlunk** (Apple) has **0** of 8 Timecharms, **0** of 52 Enigma Souls, and earned **12** Motes in all.",
    );
    for member in [json!({}), json!({"rift": {}})] {
        let none = "No Rift progress found for PolarBlunk (Apple).";
        assert_answers("rift", &member, none);
    }
}

#[test]
fn trees_shows_the_tree_gifts_with_the_most_first() {
    let none = "No Tree Gifts found for PolarBlunk (Apple).";
    for (gifts, expected) in [
        (
            json!({
                "FIG": 700, "MANGROVE": 520, "HELIX": 1_900, "milestone_tier_claimed": {"FIG": 4},
            }),
            "**PolarBlunk** (Apple) **3,120** Tree Gifts, Helix 1,900, Fig 700, Mangrove 520",
        ),
        (
            json!({"FIG": 1}),
            "**PolarBlunk** (Apple) **1** Tree Gift, Fig 1, Mangrove 0, Helix 0",
        ),
        (json!({"milestone_tier_claimed": {}}), none),
        (json!(null), none),
    ] {
        assert_answers(
            "trees",
            &json!({"foraging": {"tree_gifts": gifts}}),
            expected,
        );
    }
    assert_answers("trees", &json!({}), none);
}

#[test]
fn dragons_shows_the_placed_eyes_and_the_most_damage() {
    let none = "No dragon fights found for PolarBlunk (Apple).";
    for (fight, expected) in [
        (
            json!({
                "summoning_eyes_contributed": {"old": 20, "total": 120},
                "amount_summoned": {"old": 5, "total": 30},
                "most_damage": {"old": 1_000_000.0, "best": 12_500_000.4},
            }),
            "**PolarBlunk** (Apple) placed **120** Summoning Eyes for **30** dragons, most damage to one **12.5M**.",
        ),
        (
            json!({"summoning_eyes_contributed": {"total": 1}, "amount_summoned": {"total": 1}}),
            "**PolarBlunk** (Apple) placed **1** Summoning Eye for **1** dragon.",
        ),
        // A player can fight a dragon that others summoned.
        (
            json!({"most_damage": {"best": 900}}),
            "**PolarBlunk** (Apple) placed **0** Summoning Eyes for **0** dragons, most damage to one **900**.",
        ),
        (json!({}), none),
        (json!(null), none),
    ] {
        let member = json!({"player_stats": {"end_island": {"dragon_fight": fight}}});
        assert_answers("dragons", &member, expected);
    }
    assert_answers("dragons", &json!({}), none);
}

fn asks_with_longest_values(player: &str, command: &str) -> Asked {
    let entries = |count: usize| vec![json!({"type": "A"}); count];
    let attributes = (0..999).map(|id| (format!("attribute_{id}"), json!(1)));
    let trap = json!({"shard": "OBSIDIAN_DEFENDER", "capture_time": 1_700_086_340_000_u64});
    let member = json!({
        "events": {"easter": {"chocolate_level": 6, "total_chocolate": 999_900_000_000_000_u64}},
        "shards": {"owned": entries(999), "fused": 9_999_999, "traps": {"active_traps": vec![trap; 9]}},
        "attributes": {"stacks": Value::Object(attributes.collect())},
        "rift": {
            "gallery": {"secured_trophies": entries(8)}, "enigma": {"found_souls": entries(52)},
        },
        "foraging": {"tree_gifts": {"FIG": 9_999_999, "MANGROVE": 9_999_999, "HELIX": 9_999_999}},
        "player_stats": {
            "kills": {"worm_5": 9_999_999, "scatha_10": 9_999_999},
            "rift": {"lifetime_motes_earned": 999_900_000_000_u64},
            "end_island": {"dragon_fight": {
                "summoning_eyes_contributed": {"total": 9_999_999},
                "amount_summoned": {"total": 9_999_999},
                "most_damage": {"best": 999_900_000_000_u64},
            }},
        },
    });
    let profiles = polarblunk_profiles(member).replace("\"Apple\"", "\"Pomegranate\"");
    let answer = fetched(Fetch::Profiles(POLARBLUNK), &profiles);
    asks(player, command, vec![answer])
}

fn longest_harvest(player: &str) -> Asked {
    let body = json!({"success": true, "garden": {
        "resources_collected": {"INK_SACK:3": 999_900_000_000_u64},
        "crop_upgrade_levels": {"INK_SACK:3": 99},
    }});
    let garden = fetched(garden_of(PROFILE_ID), &body.to_string());
    asks(player, "!garden {player} cocoa", vec![profiles(), garden])
}

fn longest_nucleus(player: &str) -> Asked {
    let treasures = fetched(Fetch::Player(POLARBLUNK), &nucleus::found(9_999_999));
    asks(player, "!nucleus", vec![treasures, profiles()])
}

pub(super) const FIND_ROWS: &[Row] = &[
    (
        "chocolate",
        |player| asks_with_longest_values(player, "!chocolate"),
        &[
            "{player} (Pomegranate) Chocolate Factory 6, 999.9T chocolate in all, 0 different rabbits",
        ],
    ),
    (
        "scatha",
        |player| asks_with_longest_values(player, "!scatha"),
        &[
            "{player} (Pomegranate) killed 9,999,999 Stoneworms and 9,999,999 Scathas, 50% of them Scathas.",
        ],
    ),
    (
        "shards",
        |player| asks_with_longest_values(player, "!shards"),
        &[
            "{player} (Pomegranate) owns 999 different shards, has 999 attributes, and did 9,999,999 fusions.",
        ],
    ),
    (
        "traps",
        |player| asks_with_longest_values(player, "!traps"),
        &[
            "{player} (Pomegranate) 9 Huntraps out, Obsidian Defender in 23h 58m, Obsidian Defender in 23h 58m, ",
            ", and ",
            " more",
        ],
    ),
    (
        "rift",
        |player| asks_with_longest_values(player, "!rift"),
        &[
            "{player} (Pomegranate) has 8 of 8 Timecharms, 52 of 52 Enigma Souls, and earned 999.9B Motes in all.",
        ],
    ),
    (
        "trees",
        |player| asks_with_longest_values(player, "!trees"),
        &[
            "{player} (Pomegranate) 29,999,997 Tree Gifts, Fig 9,999,999, Mangrove 9,999,999, Helix 9,999,999",
        ],
    ),
    (
        "dragons",
        |player| asks_with_longest_values(player, "!dragons"),
        &[
            "{player} (Pomegranate) placed 9,999,999 Summoning Eyes for 9,999,999 dragons, most damage to one 999.9B.",
        ],
    ),
    (
        "garden",
        longest_harvest,
        &["{player} (Pomegranate) harvested 999.9B Cocoa Beans in the Garden, crop upgrade 99."],
    ),
    (
        "nucleus",
        longest_nucleus,
        &[
            "{player} (Pomegranate) 1,234,567 Crystal Nucleus runs, 9,999,999 Mines of Divan treasures on all profiles",
        ],
    ),
];
