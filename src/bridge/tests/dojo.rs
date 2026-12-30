// The lookup of a player's scores in the Dojo. The profiles are written by hand.
use serde_json::{Value, json};

use super::answer_ages::polarblunk_profiles;
use super::live_answers::from_both;
use super::skyblock_lookups::told_lookup;
use super::*;

// The line in the game and the text in the bridge channel, which are the same for a command from
// the game and from Discord.
fn shown(member: Value) -> (String, String) {
    let [in_game, on_discord] = from_both("!dojo PolarBlunk").map(|asks| {
        let (mut core, now) = ready_core_with(knows_steve());
        told_lookup(&mut core, asks, &polarblunk_profiles(member.clone()), now)
    });
    assert_eq!(in_game, on_discord);
    in_game
}

fn with_dojo(dojo: Value) -> Value {
    json!({"nether_island_player_data": {"dojo": dojo}})
}

#[test]
fn dojo_shows_the_score_of_each_test_in_the_order_of_the_game() {
    let (line, post) = shown(with_dojo(json!({
        "dojo_points_archer": 650,
        "dojo_points_fireball": 510,
        "dojo_points_lock_head": 300,
        "dojo_points_mob_kb": 1000,
        "dojo_points_snake": 420,
        "dojo_points_sword_swap": 900,
        "dojo_points_wall_jump": 800,
        "dojo_time_mob_kb": 100_000,
    })));
    assert_eq!(
        line,
        "gc PolarBlunk (Apple) Dojo total 4,580, Force 1,000, Stamina 800, Mastery 650, Discipline 900, Swiftness 420, Control 300, Tenacity 510"
    );
    assert_eq!(
        post,
        "**PolarBlunk** (Apple) Dojo total **4,580**, Force 1,000, Stamina 800, Mastery 650, Discipline 900, Swiftness 420, Control 300, Tenacity 510"
    );
}

#[test]
fn a_test_of_the_dojo_without_a_score_shows_0() {
    let (line, _) = shown(with_dojo(json!({
        "dojo_points_archer": 650,
        "dojo_points_fireball": 510,
        "dojo_points_lock_head": 300,
        "dojo_points_mob_kb": 1000,
        "dojo_points_sword_swap": 900,
        "dojo_points_wall_jump": 800,
        "dojo_time_snake": 41_000,
    })));
    assert_eq!(
        line,
        "gc PolarBlunk (Apple) Dojo total 4,160, Force 1,000, Stamina 800, Mastery 650, Discipline 900, Swiftness 0, Control 300, Tenacity 510"
    );
}

#[test]
fn a_profile_without_a_dojo_score_says_so() {
    for member in [
        json!({}),
        json!({"nether_island_player_data": {"mages_reputation": 5}}),
        with_dojo(json!({})),
        with_dojo(json!({"dojo_time_mob_kb": 100_000})),
    ] {
        let none = "PolarBlunk (Apple) has no Dojo scores.";
        assert_eq!(shown(member), (format!("gc {none}"), none.into()));
    }
}
