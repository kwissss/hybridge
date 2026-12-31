// The gains of the commands that count more than one field of the player's profile, or that read
// other data than it.
use serde_json::{Value, json};

use super::commissions::did;
use super::gains::{DAY, Shown, World, found, line_after, profile};
use super::networth::{museums, profile_id};
use super::next_rank_promotions::failed;
use super::skyblock_lookups::HYPIXEL_MEMBER_PROFILES;
use super::*;
use crate::bridge::all_commands;

// Hypixel no longer gives the minions of a member who left the co-op.
#[test]
fn minions_show_no_gain_after_a_member_with_minions_left_the_co_op() {
    let co_op = |own: Value, other: Value| {
        let mut profile = profile(&json!({"player_data": {"crafted_generators": own}}));
        profile["members"][STEVE.as_str()] = json!({"player_data": other});
        profile
    };
    let steve = json!({"crafted_generators": ["COAL_1", "COAL_2", "WHEAT_1"]});
    let before = co_op(json!(["WHEAT_1"]), steve.clone());
    for (label, now, expected) in [
        (
            "left",
            co_op(json!(["WHEAT_1", "WHEAT_2"]), json!({})),
            "2 unique minions, 5 minion slots, next slot at 5",
        ),
        (
            "still there",
            co_op(json!(["WHEAT_1", "WHEAT_2"]), steve),
            "4 (+1) unique minions, 5 minion slots, next slot at 5",
        ),
    ] {
        assert_eq!(
            line_after(&[(DAY, before.clone())], "!minions PolarBlunk", &now),
            format!("PolarBlunk (Apple) {expected}"),
            "{label}"
        );
    }
}

// The IDs are longer than any that Hypixel has. The list is cut as if the total had no gain.
#[test]
fn the_gain_of_all_kills_or_deaths_pushes_no_entry_out_of_the_list() {
    let id = |mob: char| mob.to_string().repeat(33);
    let of = |total: u64, last: usize| {
        let mut counts = json!({"total": total, "e".repeat(last): 5});
        for (mob, count) in ('a'..='d').zip([9, 8, 7, 6]) {
            counts[id(mob)] = count.into();
        }
        profile(&json!({"player_stats": {"kills": counts, "deaths": counts}}))
    };
    let names = |last: usize| {
        let name = |id: String| id[..1].to_uppercase() + &id[1..];
        let entries = ('a'..='d').zip([9, 8, 7, 6]);
        let mut names: Vec<String> = entries
            .map(|(mob, count)| format!("{} {count}", name(id(mob))))
            .collect();
        names.push(format!("{} 5", name("e".repeat(last))));
        names.join(", ")
    };
    for (command, start, end, last) in [
        ("!kills", "killed 1,204{} mobs, top kills ", ".", 12),
        ("!deaths", "died 1,204{} times, ", "", 24),
    ] {
        for (last, fits) in [(last, false), (last - 7, true)] {
            let mut world = World::new();
            world.read_before(DAY, &[of(1_000, last)]);
            let command = format!("{command} PolarBlunk");
            let shown = world.asks(0, &command, &found(&[of(1_204, last)]));
            let line = |gain: &str| {
                let start = start.replace("{}", gain);
                format!("PolarBlunk (Apple) {start}{}{end}", names(last))
            };
            assert_eq!(shown.line, line(if fits { " (+204)" } else { "" }));
            assert_eq!(shown.post.replace("**", ""), line(" (+204)"));
        }
    }
}

const PLAYER: Fetch = Fetch::Player(POLARBLUNK);
const NO_FIELDS: &str = r#"{"success":true,"player":{"achievements":{}}}"#;

fn museum() -> Fetch {
    Fetch::Museum(profile_id())
}

fn garden() -> Fetch {
    Fetch::Garden(profile_id())
}

fn donated(by: PlayerUuid, items: usize) -> String {
    let items: serde_json::Map<String, Value> = (0..items)
        .map(|index| (format!("ITEM_{index}"), json!({"donated_time": 1})))
        .collect();
    museums(json!({by.as_str(): {"value": 4_200_000_000_u64, "items": items}})).to_string()
}

fn served(visitors: Value, harvested: Value) -> String {
    json!({"success": true, "garden": {
        "garden_experience": 70,
        "commission_data": {"total_completed": visitors, "unique_npcs_served": 84},
        "resources_collected": harvested,
        "crop_upgrade_levels": {"WHEAT": 7},
    }})
    .to_string()
}

// What the bridge says when this record is a week old and Hypixel now gives this answer.
fn shown(command: &str, before: (Fetch, String), now: (Fetch, String)) -> Shown {
    let mut world = World::new();
    world.answered_before(7 * DAY, before.0, before.1);
    let profiles = found(&[profile(&json!({}))]);
    let answers = |fetch: Fetch| match fetch {
        Fetch::Profiles(_) => profiles(fetch),
        _ if fetch == now.0 => fetched(fetch, &now.1),
        fetch => panic!("{fetch:?}"),
    };
    let shown = world.asks(0, command, &answers);
    // The week counts back from the read, also when the answer comes from memory.
    let later = world.asks(1_800, command, &|fetch| panic!("{fetch:?}"));
    assert_eq!(later.line, shown.line, "{command}");
    shown
}

#[test]
fn a_command_about_other_data_than_a_profile_shows_its_gain_too() {
    for (command, fetch, before, now, post) in [
        (
            "!commissions PolarBlunk",
            PLAYER,
            did(1_000),
            did(2_204),
            "**PolarBlunk** has done **2,204** (+1,204) mining commissions.",
        ),
        (
            "!museum PolarBlunk",
            museum(),
            donated(POLARBLUNK, 310),
            donated(POLARBLUNK, 312),
            "**PolarBlunk** (Apple) donated **312** (+2) items to the museum, worth **4.2B**.",
        ),
        (
            "!garden PolarBlunk",
            garden(),
            served(json!(1_400), json!({})),
            served(json!(1_480), json!({})),
            "**PolarBlunk** (Apple) Garden level **2**, **1,480** (+80) visitors served, **84** unique visitors",
        ),
        (
            "!garden PolarBlunk wheat",
            garden(),
            served(json!(1), json!({"WHEAT": 11_999_000})),
            served(json!(1), json!({"WHEAT": 12_400_000})),
            "**PolarBlunk** (Apple) harvested **12.4M** (+401K) Wheat in the Garden, crop upgrade **7**.",
        ),
        // Hypixel leaves out a crop that nobody harvested.
        (
            "!garden PolarBlunk wheat",
            garden(),
            served(json!(1), json!({"CACTUS": 5})),
            served(json!(1), json!({"WHEAT": 900})),
            "**PolarBlunk** (Apple) harvested **900** (+900) Wheat in the Garden, crop upgrade **7**.",
        ),
    ] {
        let shown = shown(command, (fetch.clone(), before), (fetch, now));
        assert_eq!(shown.post, post);
        assert_eq!(shown.line, post.replace("**", ""));
    }
}

#[test]
fn other_data_than_a_profile_counts_only_from_a_record_of_the_same_with_the_number() {
    let pear = ProfileId::parse("33333333-3333-3333-3333-333333333333").unwrap();
    let commissions = "PolarBlunk has done 5 mining commissions.";
    let items = "PolarBlunk (Apple) donated 5 items to the museum, worth 4.2B.";
    let visitors = "PolarBlunk (Apple) Garden level 2, 5 visitors served, 84 unique visitors";
    let wheat = "PolarBlunk (Apple) harvested 5 Wheat in the Garden, crop upgrade 7.";
    let of_now = || served(json!(5), json!({"WHEAT": 5}));
    for (command, record, before, fetch, now, expected) in [
        (
            "commissions",
            PLAYER,
            did(1),
            PLAYER,
            did(5),
            "PolarBlunk has done 5 (+4) mining commissions.",
        ),
        (
            "commissions",
            PLAYER,
            NO_FIELDS.into(),
            PLAYER,
            did(5),
            commissions,
        ),
        (
            "commissions",
            Fetch::Player(STEVE),
            did(1),
            PLAYER,
            did(5),
            commissions,
        ),
        (
            "museum",
            museum(),
            donated(STEVE, 1),
            museum(),
            donated(POLARBLUNK, 5),
            items,
        ),
        (
            "museum",
            Fetch::Museum(pear),
            donated(POLARBLUNK, 1),
            museum(),
            donated(POLARBLUNK, 5),
            items,
        ),
        (
            "garden",
            garden(),
            served(Value::Null, json!({})),
            garden(),
            of_now(),
            visitors,
        ),
        (
            "garden",
            Fetch::Garden(pear),
            served(json!(1), json!({})),
            garden(),
            of_now(),
            visitors,
        ),
        (
            "garden wheat",
            garden(),
            served(json!(1), Value::Null),
            garden(),
            of_now(),
            wheat,
        ),
    ] {
        let (name, crop) = command.split_once(' ').unwrap_or((command, ""));
        let command = format!("!{name} PolarBlunk {crop}");
        let shown = shown(&command, (record, before), (fetch, now));
        assert_eq!(shown.line, expected, "{command}");
    }
}

// The longest names, with each number above a billion where Hypixel can give one.
#[test]
fn the_longest_line_about_other_data_than_a_profile_has_room_for_its_gain() {
    let player = "ExampleMember_01";
    let many = 1_234_567_890_u64;
    let mut pomegranate = profile(&json!({}));
    pomegranate["cute_name"] = "Pomegranate".into();
    let profiles = found(&[pomegranate]);
    let served = |visitors: u64| served(json!(visitors), json!({"INK_SACK:3": visitors}));
    for (command, fetch, before, now, expected) in [
        (
            "commissions",
            PLAYER,
            did(0),
            did(many),
            "has done 1,234,567,890 (+1,234,567,890) mining commissions.",
        ),
        (
            "museum",
            museum(),
            donated(POLARBLUNK, 0),
            donated(POLARBLUNK, 1_234),
            "(Pomegranate) donated 1,234 (+1,234) items to the museum, worth 4.2B.",
        ),
        (
            "garden",
            garden(),
            served(0),
            served(many),
            "(Pomegranate) Garden level 2, 1,234,567,890 (+1,234,567,890) visitors served, 84 unique visitors",
        ),
        (
            "garden cocoa",
            garden(),
            served(0),
            served(many),
            "(Pomegranate) harvested 1.2B (+1.2B) Cocoa Beans in the Garden.",
        ),
    ] {
        let mut world = World::with(settings(), player);
        world.answered_before(DAY, fetch, before);
        let (name, crop) = command.split_once(' ').unwrap_or((command, ""));
        let answers = |fetch: Fetch| match fetch {
            Fetch::Profiles(_) => profiles(fetch),
            fetch => fetched(fetch, &now),
        };
        let tries = world.tries(&format!("!{name} {player} {crop}"), &answers);
        assert!(
            tries[1].starts_with(&format!("gc {player} {expected} ")),
            "{tries:?}"
        );
    }
}

// The commands with a gain that have their rows in the table of gain_lines.rs come from there. These
// have theirs in pridge_gain_lines.rs, in coin_changes.rs, and in this file. A new command about a
// player goes here or into the list of those without a gain.
const OTHERS_WITH_GAINS: [&str; 12] = [
    "pb",
    "level",
    "skills",
    "slayer",
    "floor",
    "trophyfish",
    "collection",
    "purse",
    "networth",
    "commissions",
    "museum",
    "garden",
];

// `!coleweight` has a gain of its own.
const WITHOUT_GAINS: [&str; 19] = [
    "sb",
    "profiles",
    "lastrun",
    "essence",
    "sack",
    "damage",
    "ap",
    "pet",
    "dojo",
    "faction",
    "jacob",
    "traps",
    "powder",
    "hotm",
    "fossils",
    "hotf",
    "forge",
    "coleweight",
    "bingo",
];

#[test]
fn each_command_about_a_player_has_a_gain_test_or_no_gain() {
    let answers = |fetch: Fetch| match &fetch {
        Fetch::Profiles(_) => fetched(fetch, HYPIXEL_MEMBER_PROFILES),
        Fetch::BestiaryFamilies => super::bestiary::families(),
        Fetch::Collections => super::collections::collections(),
        _ => failed(&fetch),
    };
    let mut with_gains: Vec<&str> = (super::gain_lines::commands().iter())
        .map(|(command, ..)| command.trim_start_matches('!'))
        .chain(OTHERS_WITH_GAINS)
        .collect();
    let mut world = World::new();
    let mut without = Vec::new();
    for definition in all_commands() {
        let name = definition.name;
        if let Some(at) = with_gains.iter().position(|one| *one == name) {
            with_gains.remove(at);
        } else if (definition.category).is_some_and(|one| one.name() == "SkyBlock")
            && (definition.arguments.iter()).any(|argument| argument.name == "player")
        {
            assert!(
                !world.reads_history(&format!("!{name} PolarBlunk"), &answers),
                "{name}"
            );
            without.push(name);
        }
    }
    assert!(with_gains.is_empty(), "{with_gains:?}");
    assert_eq!(without, WITHOUT_GAINS);
}
