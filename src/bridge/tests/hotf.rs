// The lookup of the Heart of the Forest. The profiles are written by hand.
use serde_json::{Value, json};

use super::answer_ages::polarblunk_profiles;
use super::live_answers::from_both;
use super::skyblock_lookups::{game_answer, told_lookup};
use super::*;

fn answer(member: Value) -> String {
    game_answer("!hotf PolarBlunk", &polarblunk_profiles(member))
}

fn with_experience(experience: u64) -> Value {
    json!({"skill_tree": {"experience": {"foraging": experience}}})
}

// The steps are 3,000, 9,000, 25,000, 60,000, 100,000, 150,000, and 200,000 XP.
#[test]
fn hotf_counts_the_level_from_the_experience() {
    for (experience, expected) in [
        (0, "HotF 1, 3,000 XP to level 2"),
        (2_999, "HotF 1, 1 XP to level 2"),
        (3_000, "HotF 2, 9,000 XP to level 3"),
        (11_999, "HotF 2, 1 XP to level 3"),
        (12_000, "HotF 3, 25,000 XP to level 4"),
        (37_000, "HotF 4, 60,000 XP to level 5"),
        (97_000, "HotF 5, 100,000 XP to level 6"),
        (197_000, "HotF 6, 150,000 XP to level 7"),
        (347_000, "HotF 7, 200,000 XP to level 8"),
        (546_999, "HotF 7, 1 XP to level 8"),
        (547_000, "HotF 8"),
        (9_000_000, "HotF 8"),
    ] {
        assert_eq!(
            answer(with_experience(experience)),
            format!("PolarBlunk (Apple) {expected}")
        );
    }
}

// Each slot has another level of Center of the Forest.
#[test]
fn hotf_shows_the_skill_tree_slot_in_use() {
    for (selected, level) in [
        (json!(null), 1),
        (json!({"mining": 3}), 1),
        (json!({"foraging": 1}), 1),
        (json!({"foraging": 2, "mining": 3}), 2),
        (json!({"foraging": 3}), 3),
        (json!({"foraging": 4}), 4),
        (json!({"foraging": 5}), 5),
    ] {
        let mut member = with_experience(306_000);
        member["skill_tree"]["selected_skill_tree_slot"] = selected.clone();
        member["skill_tree"]["nodes"] = json!({
            "foraging": {"center_of_the_forest": 1},
            "foraging_2": {"center_of_the_forest": 2},
            "foraging_3": {"center_of_the_forest": 3},
            "foraging_4": {"center_of_the_forest": 4},
            "foraging_5": {"center_of_the_forest": 5},
            "mining_3": {"core_of_the_mountain": 9},
        });
        assert_eq!(
            answer(member),
            format!(
                "PolarBlunk (Apple) HotF 6, 41,000 XP to level 7, Center of the Forest {level}"
            ),
            "{selected}"
        );
    }
}

#[test]
fn hotf_leaves_a_missing_center_of_the_forest_out() {
    let mut member = with_experience(547_000);
    member["skill_tree"]["nodes"] = json!({
        "foraging": {"center_of_the_forest": 5},
        "foraging_2": {"foraging_fortune": 1},
    });
    for (slot, expected) in [
        (1, "PolarBlunk (Apple) HotF 8, Center of the Forest 5"),
        (2, "PolarBlunk (Apple) HotF 8"),
        (3, "PolarBlunk (Apple) HotF 8"),
    ] {
        member["skill_tree"]["selected_skill_tree_slot"] = json!({"foraging": slot});
        assert_eq!(answer(member.clone()), expected, "{slot}");
    }
}

#[test]
fn hotf_shows_the_whispers_that_a_player_has() {
    for (whispers, expected) in [
        (
            json!({"forest": {"total": 1_400_000, "1": {"spent": 5}}, "desert": {"total": 320_000}}),
            ", 1.4M Forest and 320K Desert Whispers",
        ),
        (
            json!({"forest": {"total": 12}, "desert": {"total": 0}}),
            ", 12 Forest Whispers",
        ),
        (json!({"desert": {"total": 12}}), ", 12 Desert Whispers"),
        (json!(null), ""),
    ] {
        let mut member = with_experience(547_000);
        member["foraging_core"] = json!({"whispers": whispers});
        assert_eq!(
            answer(member),
            format!("PolarBlunk (Apple) HotF 8{expected}")
        );
    }
}

#[test]
fn hotf_says_that_it_found_no_experience() {
    for member in [
        json!({}),
        json!({"skill_tree": {}}),
        json!({"skill_tree": {"experience": {"mining": 847_000}}}),
    ] {
        assert_eq!(
            answer(member),
            "No HotF experience found for PolarBlunk (Apple)."
        );
    }
}

#[test]
fn the_bridge_channel_shows_the_player_and_the_hotf_level_in_bold() {
    let mut member = with_experience(306_000);
    member["skill_tree"]["nodes"] = json!({"foraging": {"center_of_the_forest": 3}});
    member["foraging_core"] =
        json!({"whispers": {"forest": {"total": 1_400_000}, "desert": {"total": 320_000}}});
    let [_, asks] = from_both("!hotf PolarBlunk");
    let (mut core, now) = ready_core_with(knows_steve());
    let (_, post) = told_lookup(&mut core, asks, &polarblunk_profiles(member), now);
    assert_eq!(
        post,
        "**PolarBlunk** (Apple) HotF **6**, 41,000 XP to level 7, Center of the Forest **3**, **1.4M** Forest and **320K** Desert Whispers"
    );
}
