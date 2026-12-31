// The milestone of the bestiary, which counts each 10 tiers that the kills reach over all families.
use serde_json::{Value, json};

use super::bestiary::{answered, families};
use super::fun::steve_types;
use super::gains::{DAY, World, found, profile};
use super::live_answers::told;
use super::skyblock_lookups::apple_with;
use super::*;

// The caps of Wiki Tiki and of Smoldering Blaze, which end at 15 and at 20 tiers.
const TIERS_35: [(&str, u64); 2] = [("wiki_tiki_400", 50), ("smoldering_blaze_95", 10_000)];

fn bestiary(kills: &[(&str, u64)], claimed: Option<u64>) -> Value {
    let mut counts: serde_json::Map<String, Value> = (kills.iter())
        .map(|(mob, count)| (mob.to_string(), (*count).into()))
        .collect();
    // Hypixel puts this text beside the counts.
    counts.insert("last_killed_mob".into(), "wiki_tiki_400".into());
    json!({"kills": counts, "milestone": {"last_claimed_milestone": claimed}})
}

// The line in the game and the text in the bridge channel.
fn shown(bestiary: &Value, table: impl Fn() -> Event) -> (String, String) {
    let profiles = apple_with(|member| member["bestiary"] = bestiary.clone());
    let (mut core, now) = settled_core_with(knows_steve());
    let asks = steve_types("!be PolarBlunk");
    let (actions, _) = answered(&mut core, asks, now, &profiles, table);
    let (line, post) = told(shown_over_time(&mut core, actions, now));
    (line.strip_prefix("gc ").expect(&line).into(), post)
}

#[test]
fn the_milestone_is_a_tenth_of_the_reached_tiers_and_the_claimed_one_follows_when_it_is_lower() {
    let [tiki, blaze] = TIERS_35;
    // The first tiers of the critters named Tiki need 1, 5, 10, 15, and 25 kills of any kind.
    let critters = |each: u64| {
        ["sneaky_tiki_71", "shrieky_tiki_71", "cheeky_tiki_71"].map(|critter| (critter, each))
    };
    let with_critters = |each: u64| [&TIERS_35[..], &critters(each)].concat();
    let claimed = |milestone: u64| {
        format!(
            "**PolarBlunk** (Apple) bestiary milestone **{milestone}**, counting claimed rewards"
        )
    };
    for (label, kills, last_claimed, expected) in [
        (
            "a lower one is claimed",
            TIERS_35.to_vec(),
            Some(1),
            "**PolarBlunk** (Apple) bestiary milestone **3**, 1 claimed".into(),
        ),
        (
            "none is claimed",
            TIERS_35.to_vec(),
            None,
            "**PolarBlunk** (Apple) bestiary milestone **3**, 0 claimed".into(),
        ),
        (
            "all are claimed",
            TIERS_35.to_vec(),
            Some(3),
            "**PolarBlunk** (Apple) bestiary milestone **3**".into(),
        ),
        (
            "39 tiers",
            with_critters(6),
            Some(3),
            "**PolarBlunk** (Apple) bestiary milestone **3**".into(),
        ),
        (
            "40 tiers",
            with_critters(9),
            Some(3),
            "**PolarBlunk** (Apple) bestiary milestone **4**, 3 claimed".into(),
        ),
        (
            "kills above the cap",
            vec![(tiki.0, 9_999), blaze],
            Some(3),
            "**PolarBlunk** (Apple) bestiary milestone **3**".into(),
        ),
        ("an old table", TIERS_35.to_vec(), Some(4), claimed(4)),
        (
            "no known mob",
            vec![("new_mob_1", 9_999)],
            Some(4),
            claimed(4),
        ),
        (
            "9 tiers",
            vec![("wiki_tiki_400", 17)],
            None,
            "PolarBlunk (Apple) has claimed no bestiary milestone.".into(),
        ),
    ] {
        let (line, post) = shown(&bestiary(&kills, last_claimed), families);
        assert_eq!(post, expected, "{label}");
        assert_eq!(line, expected.replace("**", ""), "{label}");
    }
}

#[test]
fn without_a_table_the_answer_is_the_claimed_milestone() {
    let down = || fetched_with_limit(Fetch::BestiaryFamilies, 503, "<html>", None);
    let (line, _) = shown(&bestiary(&TIERS_35, Some(1)), down);
    assert_eq!(
        line,
        "PolarBlunk (Apple) bestiary milestone 1, counting claimed rewards"
    );
}

#[test]
fn a_family_in_two_areas_counts_once() {
    let tiers: Vec<u64> = (1..=10).collect();
    let bats = |areas: &[&str], mobs: [&str; 2]| json!(["Bat", areas, mobs, tiers]);
    let table = |rows: &[Value]| fetched(Fetch::BestiaryFamilies, &json!(rows).to_string());
    let bat = bats(&["Hub", "Graveyard"], ["bat_1", "bat_2"]);
    let kills = bestiary(&[("bat_1", 9), ("bat_2", 1), ("bat_3", 10)], None);
    for (label, other, milestone) in [
        ("the same", bats(&["Hub", "Ruins"], ["bat_1", "bat_2"]), 1),
        ("in another order", bats(&["Cave"], ["bat_2", "bat_1"]), 1),
        (
            "only with the same name",
            bats(&["Cave"], ["bat_3", "bat_4"]),
            2,
        ),
    ] {
        let (line, _) = shown(&kills, || table(&[bat.clone(), other.clone()]));
        let expected = format!("PolarBlunk (Apple) bestiary milestone {milestone}, 0 claimed");
        assert_eq!(line, expected, "{label}");
    }
}

#[test]
fn the_milestone_shows_its_gain() {
    let member = |kills: &[(&str, u64)]| json!({"bestiary": bestiary(kills, Some(1))});
    let answers = |member: &Value| {
        let profiles = found(&[profile(member)]);
        move |fetch| match fetch {
            Fetch::BestiaryFamilies => families(),
            _ => profiles(fetch),
        }
    };
    let mut world = World::new();
    world.read_before(DAY, &[profile(&member(&TIERS_35[..1]))]);
    let shown = world.asks(0, "!be PolarBlunk", &answers(&member(&TIERS_35)));
    let post = "**PolarBlunk** (Apple) bestiary milestone **3** (+2), 1 claimed";
    assert_eq!(shown.post, post);
    assert_eq!(shown.line, post.replace("**", ""));
}
