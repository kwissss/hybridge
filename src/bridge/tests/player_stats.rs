// The lookups of deaths, fishing, minions, and the Critter Safari. The profiles are written by hand.
use serde_json::{Value, json};

use super::answer_ages::polarblunk_profiles;
use super::bold_lines::last_post;
use super::profiles::{body, profile, selected};
use super::skyblock_lookups::{MOJANG_POLARBLUNK, game_answer};
use super::*;

fn answer(command: &str, member: Value) -> String {
    game_answer(command, &polarblunk_profiles(member))
}

#[test]
fn deaths_shows_the_total_and_the_five_highest_causes() {
    let none = "No deaths found for PolarBlunk (Apple).";
    for (deaths, expected) in [
        (
            json!({
                "total": 1_204, "enderman": 44, "gaia_construct": 1_211, "spider": 43, "thunder": 96,
                "void": 58, "zombie": 140,
            }),
            "PolarBlunk (Apple) died 1,204 times, Gaia Construct 1,211, Zombie 140, Thunder 96, Void 58, Enderman 44",
        ),
        (
            json!({
                "total": 500, "unknown": 200, "void": 100, "zombie": 80, "fire": 50, "wolf": 40,
                "drowning": 20, "spider": 10,
            }),
            "PolarBlunk (Apple) died 500 times, Void 100, Zombie 80, Fire 50, Wolf 40, Drowning 20",
        ),
        (
            json!({"total": 9, "void": 5, "fire": 4, "wolf": 0}),
            "PolarBlunk (Apple) died 9 times, Void 5, Fire 4",
        ),
        (
            json!({"total": 1, "void": 1}),
            "PolarBlunk (Apple) died 1 time, Void 1",
        ),
        (
            json!({"total": 3, "unknown": 3}),
            "PolarBlunk (Apple) died 3 times",
        ),
        (json!({"total": 0}), none),
        (json!(null), none),
    ] {
        let member = json!({
            "player_stats": {"deaths": deaths},
            "player_data": {"death_count": 7},
        });
        assert_eq!(answer("!deaths PolarBlunk", member), expected);
    }
    assert_eq!(answer("!deaths PolarBlunk", json!({})), none);
}

// Hypixel sets no limit for the ID of a cause.
#[test]
fn deaths_shows_only_the_causes_that_fit_in_the_game() {
    let member = json!({"player_stats": {"deaths": {
        "total": 1_500,
        "the_first_cause_with_a_very_long_name": 500,
        "the_second_cause_with_a_very_long_name": 400,
        "the_third_cause_with_a_very_long_name": 300,
        "the_fourth_cause_with_a_very_long_name": 200,
        "the_fifth_cause_with_a_very_long_name": 100,
    }}});
    assert_eq!(
        answer("!deaths PolarBlunk", member),
        "PolarBlunk (Apple) died 1,500 times, The First Cause With a Very Long Name 500, The Second Cause With a Very Long Name 400, The Third Cause With a Very Long Name 300, The Fourth Cause With a Very Long Name 200"
    );
}

#[test]
fn fishing_leaves_out_each_part_that_is_missing_or_zero() {
    let none = "No catches found for PolarBlunk (Apple).";
    for (fished, sea_creatures, expected) in [
        (
            json!({"total": 48_210, "treasure": 5_120, "large_treasure": 610, "outstanding": 58, "trophy_frog": 214}),
            json!(9_120),
            "PolarBlunk (Apple) 48,210 catches, 9,120 sea creatures, 5,120 good catches, 610 great catches, 58 outstanding catches, 214 trophy frogs",
        ),
        (
            json!({"total": 48_210, "treasure": 5_120, "large_treasure": 610}),
            json!(9_120),
            "PolarBlunk (Apple) 48,210 catches, 9,120 sea creatures, 5,120 good catches, 610 great catches",
        ),
        (
            json!({"total": 48_210, "treasure": 5_120, "large_treasure": 0, "trophy_frog": 214}),
            json!(null),
            "PolarBlunk (Apple) 48,210 catches, 5,120 good catches, 214 trophy frogs",
        ),
        (
            json!({"total": 1, "treasure": 1, "large_treasure": 1, "outstanding": 1, "trophy_frog": 1}),
            json!(1),
            "PolarBlunk (Apple) 1 catch, 1 sea creature, 1 good catch, 1 great catch, 1 outstanding catch, 1 trophy frog",
        ),
        (
            json!(null),
            json!(12),
            "PolarBlunk (Apple) 12 sea creatures",
        ),
        (json!({"total": 0}), json!(0), none),
        (json!(null), json!(null), none),
    ] {
        let member = json!({"player_stats": {
            "items_fished": fished,
            "pets": {"milestone": {"sea_creatures_killed": sea_creatures}},
            "sea_creature_kills": 77,
        }});
        assert_eq!(answer("!fishing PolarBlunk", member), expected);
    }
    assert_eq!(answer("!fishing PolarBlunk", json!({})), none);
}

// A profile where PolarBlunk and each other member crafted these.
fn with_minions(mut profile: Value, own: Value, others: &[Value], upgrades: Value) -> Value {
    profile["members"][POLARBLUNK.as_str()]["player_data"] = json!({"crafted_generators": own});
    for (index, crafted) in others.iter().enumerate() {
        profile["members"][format!("{index:032}")] =
            json!({"player_data": {"crafted_generators": crafted}});
    }
    profile["community_upgrades"] = json!({"upgrade_states": upgrades});
    profile
}

#[test]
fn minions_counts_the_different_ones_of_the_co_op_and_the_bought_slots() {
    let none = "No minions found for PolarBlunk (Apple).";
    let slots = |tier: u64| json!({"upgrade": "minion_slots", "tier": tier});
    for (label, own, others, upgrades, expected) in [
        (
            "two members who crafted the same ones, and a member without the list",
            json!(["SLIME_9", "SLIME_10", "COAL_1"]),
            vec![json!(["SLIME_9", "SLIME_10", "WHEAT_1"]), json!(null)],
            json!([slots(1), slots(3), {"upgrade": "island_size", "tier": 7}, slots(2)]),
            "PolarBlunk (Apple) 4 unique minions, 8 minion slots (3 bought), next slot at 5",
        ),
        (
            "no bought slots",
            json!(["SLIME_9", "SLIME_10"]),
            vec![],
            json!([{"upgrade": "island_size", "tier": 7}]),
            "PolarBlunk (Apple) 2 unique minions, 5 minion slots, next slot at 5",
        ),
        (
            "one of each",
            json!(["SLIME_1", "SLIME_1"]),
            vec![],
            json!([slots(1)]),
            "PolarBlunk (Apple) 1 unique minion, 6 minion slots (1 bought), next slot at 5",
        ),
        (
            "only the others crafted some",
            json!(null),
            vec![json!(["SLIME_1"]), json!(["SLIME_2"])],
            json!(null),
            "PolarBlunk (Apple) 2 unique minions, 5 minion slots, next slot at 5",
        ),
        (
            "nobody crafted one",
            json!(null),
            vec![json!(null)],
            json!([slots(3)]),
            none,
        ),
    ] {
        let apple = with_minions(selected(profile("Apple", 3)), own, &others, upgrades);
        let line = game_answer("!minions PolarBlunk", &body(&[apple]));
        assert_eq!(line, expected, "{label}");
    }
    assert_eq!(answer("!minions PolarBlunk", json!({})), none);
}

#[test]
fn minions_are_those_of_the_profile_that_the_lookup_names() {
    let slots = |tier: u64| json!([{"upgrade": "minion_slots", "tier": tier}]);
    let profiles = body(&[
        with_minions(
            selected(profile("Apple", 3)),
            json!(["SLIME_1"]),
            &[json!(["SLIME_2"])],
            slots(1),
        ),
        with_minions(
            profile("Pear", 4),
            json!(["COAL_1", "COAL_2"]),
            &[json!(["COAL_3"])],
            slots(4),
        ),
    ]);
    for (command, expected) in [
        (
            "!minions PolarBlunk",
            "PolarBlunk (Apple) 2 unique minions, 6 minion slots (1 bought), next slot at 5",
        ),
        (
            "!minions PolarBlunk pear",
            "PolarBlunk (Pear) 3 unique minions, 9 minion slots (4 bought), next slot at 5",
        ),
    ] {
        assert_eq!(game_answer(command, &profiles), expected, "{command}");
    }
}

// The steps are those of the wiki page Minions.
#[test]
fn the_minion_slots_follow_the_number_of_unique_minions() {
    for (crafted, slots, next) in [
        (4, 5, Some(5)),
        (5, 6, Some(15)),
        (74, 9, Some(75)),
        (299, 18, Some(300)),
        (300, 19, Some(350)),
        (412, 21, Some(450)),
        (699, 26, Some(700)),
        (700, 27, None),
        (750, 27, None),
    ] {
        let minions: Vec<String> = (0..crafted).map(|tier| format!("SLIME_{tier}")).collect();
        let member = json!({"player_data": {"crafted_generators": minions}});
        let next = next.map_or(String::new(), |next: u64| format!(", next slot at {next}"));
        assert_eq!(
            answer("!minions PolarBlunk", member),
            format!("PolarBlunk (Apple) {crafted} unique minions, {slots} minion slots{next}")
        );
    }
}

#[test]
fn safari_shows_the_biomes_with_the_highest_first_and_the_sparkling_critters() {
    let none = "No critters found for PolarBlunk (Apple).";
    for (safari, expected) in [
        (
            json!({
                "biome_captures": {"haunted": 84, "icy": 98, "forest": 110, "cavern": 1_120},
                "total_captured_sparkling_critters": 7,
                "discovered_critters": ["ONE", "TWO", "THREE"],
            }),
            "PolarBlunk (Apple) 1,412 critters, Critterdex 3 of 37, Cavern 1,120, Forest 110, Icy 98, Haunted 84, 7 sparkling",
        ),
        (
            json!({
                "biome_captures": {"cavern": 1, "forest": 2, "icy": 3, "haunted": 4},
                "total_captured_sparkling_critters": 0,
            }),
            "PolarBlunk (Apple) 10 critters, Haunted 4, Icy 3, Forest 2, Cavern 1",
        ),
        (
            json!({"biome_captures": {"icy": 1}}),
            "PolarBlunk (Apple) 1 critter, Icy 1, Cavern 0, Forest 0, Haunted 0",
        ),
        (
            json!({"biome_captures": {}, "total_captured_sparkling_critters": 0}),
            none,
        ),
        (json!(null), none),
    ] {
        let line = answer("!safari PolarBlunk", json!({ "safari": safari }));
        assert_eq!(line, expected);
    }
    assert_eq!(answer("!safari PolarBlunk", json!({})), none);
}

#[test]
fn the_bridge_channel_shows_the_player_and_the_results_in_bold() {
    let member = json!({
        "player_stats": {
            "deaths": {"total": 1_204, "gaia_construct": 211},
            "items_fished": {"total": 48_210, "treasure": 5_120},
        },
        "player_data": {"crafted_generators": ["SLIME_9", "SLIME_10"]},
        "safari": {"biome_captures": {"icy": 98}, "total_captured_sparkling_critters": 7},
    });
    for (command, expected) in [
        (
            "!deaths PolarBlunk",
            "**PolarBlunk** (Apple) died **1,204** times, Gaia Construct 211",
        ),
        (
            "!fishing PolarBlunk",
            "**PolarBlunk** (Apple) **48,210** catches, **5,120** good catches",
        ),
        (
            "!minions PolarBlunk",
            "**PolarBlunk** (Apple) **2** unique minions, **8** minion slots (3 bought), next slot at 5",
        ),
        (
            "!safari PolarBlunk",
            "**PolarBlunk** (Apple) **98** critters, Icy 98, Cavern 0, Forest 0, Haunted 0, **7** sparkling",
        ),
    ] {
        let (mut core, now) = ready_core_with(knows_steve());
        let mut actions = core.handle(discord("Alice", command), now);
        let name = Fetch::UuidOfName("polarblunk".into());
        actions.extend(core.handle(fetched(name, MOJANG_POLARBLUNK), now));
        let mut profiles: Value =
            serde_json::from_str(&polarblunk_profiles(member.clone())).unwrap();
        profiles["profiles"][0]["community_upgrades"]["upgrade_states"] =
            json!([{"upgrade": "minion_slots", "tier": 3}]);
        let answer = fetched(Fetch::Profiles(POLARBLUNK), &profiles.to_string());
        actions.extend(core.handle(answer, now));
        let actions = shown_over_time(&mut core, actions, now);
        assert_eq!(last_post(&actions), expected);
    }
}
