// !jacob shows the medals of Jacob's Farming Contests. The profiles are written by hand.
use serde_json::{Map, Value, json};

use super::answer_ages::polarblunk_profiles;
use super::profile_finds::assert_answers;
use super::worst_name_profiles::asks;
use super::worst_names::{Asked, Row};
use super::*;

// As many contests as the counts say, each on a day of its own. A contest without a medal has the
// medal "".
fn contests(counts: &[(&str, u32)]) -> Value {
    let medals = (counts.iter()).flat_map(|(medal, count)| (0..*count).map(move |_| *medal));
    let contests: Map<String, Value> = medals
        .enumerate()
        .map(|(day, medal)| {
            let mut contest = json!({"collected": 1_000});
            if !medal.is_empty() {
                contest["claimed_medal"] = medal.into();
            }
            (format!("{day}:3_14:INK_SACK:3"), contest)
        })
        .collect();
    contests.into()
}

fn assert_shows(contests: Value, unique_brackets: Value, expected: &str) {
    let jacob = json!({
        "medals_inv": {"gold": 77}, "contests": contests, "unique_brackets": unique_brackets,
    });
    assert_answers("jacob", &json!({"jacobs_contest": jacob}), expected);
}

const ALL_CROPS: [&str; 13] = [
    "WHEAT",
    "CARROT_ITEM",
    "POTATO_ITEM",
    "PUMPKIN",
    "MELON",
    "SUGAR_CANE",
    "CACTUS",
    "INK_SACK:3",
    "MUSHROOM_COLLECTION",
    "NETHER_STALK",
    "DOUBLE_PLANT",
    "MOONFLOWER",
    "WILD_ROSE",
];

#[test]
fn jacob_shows_the_contests_the_medals_and_the_crops_of_the_best_three() {
    assert_shows(
        contests(&[
            ("diamond", 2),
            ("platinum", 3),
            ("gold", 4),
            ("silver", 5),
            ("bronze", 6),
            ("", 1_100),
        ]),
        json!({
            "diamond": ["WHEAT", "INK_SACK:3"], "platinum": ["PUMPKIN"], "gold": ALL_CROPS,
            "silver": ["MELON"], "bronze": ["MELON"],
        }),
        "**PolarBlunk** (Apple) joined **1,120** Jacob's Contests, 2 Diamond (2 of 13 crops), 3 Platinum (1 of 13), 4 Gold (13 of 13), 5 Silver, 6 Bronze",
    );
}

#[test]
fn jacob_leaves_out_the_medals_that_a_player_does_not_have() {
    for (counts, brackets, expected) in [
        (
            vec![("platinum", 2), ("bronze", 1), ("", 1)],
            json!({"diamond": [], "platinum": ["WHEAT"], "gold": [], "silver": [], "bronze": ["MELON"]}),
            "**PolarBlunk** (Apple) joined **4** Jacob's Contests, 2 Platinum (1 of 13 crops), 1 Bronze",
        ),
        (
            vec![("silver", 2), ("bronze", 1)],
            json!({"silver": ["WHEAT"], "bronze": ["MELON"]}),
            "**PolarBlunk** (Apple) joined **3** Jacob's Contests, 2 Silver, 1 Bronze",
        ),
        (
            vec![("", 1)],
            json!(null),
            "**PolarBlunk** (Apple) joined **1** Jacob's Contest",
        ),
        (
            vec![("gold", 1)],
            json!({"gold": ["WHEAT"]}),
            "**PolarBlunk** (Apple) joined **1** Jacob's Contest, 1 Gold (1 of 13 crops)",
        ),
    ] {
        assert_shows(contests(&counts), brackets, expected);
    }
}

#[test]
fn jacob_shows_no_crops_that_it_does_not_know() {
    let medals = || contests(&[("diamond", 1), ("gold", 2)]);
    for (brackets, expected) in [
        (json!(null), "1 Diamond, 2 Gold"),
        (
            json!({"diamond": [], "gold": ["WHEAT"]}),
            "1 Diamond, 2 Gold (1 of 13 crops)",
        ),
        (
            json!({"diamond": ["DRAGON_FRUIT"], "gold": ["WHEAT", "DRAGON_FRUIT", "MELON"]}),
            "1 Diamond, 2 Gold (2 of 13 crops)",
        ),
    ] {
        let expected = format!("**PolarBlunk** (Apple) joined **3** Jacob's Contests, {expected}");
        assert_shows(medals(), brackets, &expected);
    }
}

#[test]
fn jacob_says_when_a_player_joined_no_contest() {
    for member in [
        json!({"jacobs_contest": {"medals_inv": {"gold": 2}, "contests": {}}}),
        json!({"jacobs_contest": {"talked": true}}),
        json!({}),
    ] {
        let none = "PolarBlunk (Apple) has joined no Jacob's Contests.";
        assert_answers("jacob", &member, none);
    }
}

fn longest_medals(player: &str) -> Asked {
    let medals = ["diamond", "platinum", "gold", "silver", "bronze"].map(|medal| (medal, 2_000));
    let member = json!({"jacobs_contest": {
        "contests": contests(&medals),
        "unique_brackets": {"diamond": ALL_CROPS, "platinum": ALL_CROPS, "gold": ALL_CROPS},
    }});
    let profiles = polarblunk_profiles(member).replace("\"Apple\"", "\"Pomegranate\"");
    let answer = fetched(Fetch::Profiles(POLARBLUNK), &profiles);
    asks(player, "!jacob", vec![answer])
}

pub(super) const JACOB_ROWS: &[Row] = &[(
    "jacob",
    longest_medals,
    &[
        "{player} (Pomegranate) joined 10,000 Jacob's Contests, 2,000 Diamond (13 of 13 crops), 2,000 Platinum (13 of 13), 2,000 Gold (13 of 13), 2,000 Silver, 2,000 Bronze",
    ],
)];
