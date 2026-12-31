use serde_json::{Value, json};

use super::answer_ages::polarblunk_profiles;
use super::fun::steve_types;
use super::me_in_commands::game_line;
use super::profile_facts::assert_answers;
use super::skyblock_lookups::{HYPIXEL_MEMBER_PROFILES, game_answer, game_answer_about};
use super::worst_name_profiles::asks;
use super::worst_names::Row;
use super::worst_profile::profiles;
use super::*;

// These numbers of the normal floors, and of the Master Mode floors, have one completion in a
// minute.
fn completed(normal: &[u32], master: &[u32]) -> Value {
    let floors = |numbers: &[u32]| {
        let of = |value: u32| -> Value {
            let entries = numbers
                .iter()
                .map(|number| (number.to_string(), value.into()));
            Value::Object(entries.collect())
        };
        json!({"tier_completions": of(1), "fastest_time": of(60_000)})
    };
    json!({"dungeons": {"dungeon_types": {
        "catacombs": floors(normal),
        "master_catacombs": floors(master),
    }}})
}

fn times(floor: &str) -> String {
    format!(
        "{floor} data for **PolarBlunk** (Apple): Completions: **1** \\| Fastest time: **1m** \\| \
         Fastest time (S): none \\| Fastest time (S+): none"
    )
}

#[test]
fn pb_with_a_floor_is_the_answer_of_the_floor_command() {
    let profiles = polarblunk_profiles(completed(&[3, 7], &[1, 7]));
    for floor in ["f3", "F7", "m1", "M7"] {
        let line = times(&floor.to_uppercase())
            .replace("\\|", "|")
            .replace("**", "");
        for command in [
            format!("!pb PolarBlunk {floor}"),
            format!("!{floor} PolarBlunk"),
        ] {
            assert_eq!(game_answer(&command, &profiles), line, "{command}");
        }
    }
}

#[test]
fn pb_without_a_floor_takes_the_highest_one_that_the_player_completed() {
    for (normal, master, floor) in [
        (&[1, 7][..], &[1, 2, 5][..], "M5"),
        (&[7], &[1], "M1"),
        (&[], &[1, 7], "M7"),
        (&[1, 3], &[], "F3"),
        (&[1], &[], "F1"),
    ] {
        let line = times(floor).replace("\\|", "|");
        let member = completed(normal, master);
        let answer = game_answer("!pb PolarBlunk", &polarblunk_profiles(member));
        assert_eq!(answer, line.replace("**", ""));
    }
    // a floor that the player entered and never finished
    let mut entered = completed(&[4], &[]);
    entered["dungeons"]["dungeon_types"]["master_catacombs"] =
        json!({"times_played": {"1": 3}, "tier_completions": {"1": 0}});
    let answer = game_answer("!pb PolarBlunk", &polarblunk_profiles(entered));
    assert!(answer.starts_with("F4 data for "), "{answer}");
}

#[test]
fn pb_of_a_floor_that_was_never_completed_says_so() {
    let member = completed(&[7], &[]);
    let answer = game_answer("!pb PolarBlunk m7", &polarblunk_profiles(member));
    assert_eq!(answer, "PolarBlunk (Apple) has no M7 completions.");
}

// Hypixel leaves out the dungeons of a player who never entered one.
#[test]
fn pb_of_a_player_without_a_completed_floor_says_so() {
    let none = "PolarBlunk (Apple) has completed no dungeon floor.";
    // the entrance is no floor of the commands
    for member in [json!({}), completed(&[], &[]), completed(&[0], &[])] {
        assert_answers("pb", &member, none);
    }
}

#[test]
fn pb_without_a_player_is_about_the_player_who_asks() {
    for (command, floor) in [("!pb", "M7"), ("!pb f3", "F3"), ("!pb me m1", "M1")] {
        let line = game_line(knows_steve(), steve_types(command));
        let start = format!("{floor} data for Steve (Apple): ");
        assert!(line.starts_with(&start), "{command}: {line}");
    }
}

#[test]
fn pb_takes_the_floor_before_the_player_too() {
    let runs = completed(&[3], &[7]);
    let pear =
        json!({"cute_name": "Pear", "selected": false, "members": {POLARBLUNK.as_str(): runs}});
    let mut body: Value = serde_json::from_str(&polarblunk_profiles(json!({}))).unwrap();
    body["profiles"].as_array_mut().unwrap().push(pear);
    for (words, start) in [
        ("m7 PolarBlunk", "PolarBlunk (Apple) has no M7 "),
        ("M7 PolarBlunk pear", "M7 data for PolarBlunk (Pear): "),
        ("f3 pear PolarBlunk", "F3 data for PolarBlunk (Pear): "),
    ] {
        let answer = game_answer(&format!("!pb {words}"), &body.to_string());
        assert!(answer.starts_with(start), "{words}: {answer}");
    }
    for command in ["!pb m1 me", "!pb m1 :)"] {
        let line = game_line(knows_steve(), steve_types(command));
        assert!(
            line.starts_with("M1 data for Steve (Apple): "),
            "{command}: {line}"
        );
    }
}

#[test]
fn a_player_with_the_name_of_a_floor_needs_the_floor_too() {
    let mojang = super::skyblock_lookups::MOJANG_POLARBLUNK.replace("PolarBlunk", "M7");
    let answer = game_answer_about("m7", &mojang, "!pb M7 f3", HYPIXEL_MEMBER_PROFILES);
    assert!(answer.starts_with("F3 data for M7 (Apple): "), "{answer}");
}

#[test]
fn pb_takes_a_profile_before_or_after_the_floor() {
    let mut body: Value = serde_json::from_str(&polarblunk_profiles(completed(&[1], &[]))).unwrap();
    let member = completed(&[1, 2], &[]);
    let pear =
        json!({"cute_name": "Pear", "selected": false, "members": {POLARBLUNK.as_str(): member}});
    body["profiles"].as_array_mut().unwrap().push(pear);
    let body = body.to_string();
    for (words, floor) in [
        ("pear", "F2"),
        ("pear f1", "F1"),
        ("F1 pear", "F1"),
        // a word that is no floor counts as none
        ("pear f9", "F2"),
    ] {
        let answer = game_answer(&format!("!pb PolarBlunk {words}"), &body);
        let start = format!("{floor} data for PolarBlunk (Pear): ");
        assert!(answer.starts_with(&start), "{words}: {answer}");
    }
}

pub(super) const PERSONAL_BEST_ROWS: &[Row] = &[
    (
        "pb",
        |player| asks(player, "!pb", vec![profiles()]),
        &[
            "M7 data for {player} (Pomegranate): Completions: 1,234,567 | Fastest time: 23h 59m | Fastest time (S): 23h 59m | Fastest time (S+): 23h 59m",
        ],
    ),
    (
        "pb",
        |player| {
            let none = polarblunk_profiles(json!({})).replace("Apple", "Pomegranate");
            let answer = fetched(Fetch::Profiles(POLARBLUNK), &none);
            asks(player, "!pb", vec![answer])
        },
        &["{player} (Pomegranate) has completed no dungeon floor."],
    ),
];
