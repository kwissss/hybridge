// The lookups of the Heart of the Mountain, powder, Crystal Nucleus runs, and corpses. The profiles
// are written by hand.
use serde_json::{Value, json};

use super::answer_ages::polarblunk_profiles;
use super::bold_lines::last_post;
use super::skyblock_lookups::{MOJANG_POLARBLUNK, game_answer};
use super::*;

fn answer(command: &str, member: Value) -> String {
    game_answer(command, &polarblunk_profiles(member))
}

#[test]
fn powder_shows_the_total_of_each_type_or_of_one() {
    let member = || {
        json!({
            "mining_core": {
                "powder_mithril": 17_800_000,
                "powder_mithril_total": -5_000,
                "powder_spent_mithril": 1_000_000,
                "powder_gemstone": 15_451_000,
                "powder_glacite": 4_000_000,
            },
            "skill_tree": {"nodes": {"mining": {"mining_speed": 50}}},
        })
    };
    let all = "PolarBlunk (Apple) total powder, Mithril 17.8M, Gemstone 15.5M, Glacite 4M";
    for (command, expected) in [
        ("!powder PolarBlunk", all),
        ("!powder PolarBlunk x7f", all),
        (
            "!powder PolarBlunk mithril",
            "PolarBlunk (Apple) total powder, Mithril 17.8M",
        ),
        (
            "!powder PolarBlunk Glacite",
            "PolarBlunk (Apple) total powder, Glacite 4M",
        ),
    ] {
        assert_eq!(answer(command, member()), expected, "{command}");
    }
}

#[test]
fn powder_counts_the_spent_powder_only_for_a_profile_from_before_the_skill_tree_slots() {
    let core = json!({
        "nodes": {"mining_speed": 50},
        "powder_mithril": 800_000,
        "powder_spent_mithril": 3_000_000,
        "powder_gemstone": 200,
    });
    for (label, member, expected) in [
        (
            "the old layout",
            json!({"mining_core": core}),
            "PolarBlunk (Apple) total powder, Mithril 3.8M, Gemstone 200, Glacite 0",
        ),
        (
            "the new layout without a selected slot",
            json!({
                "mining_core": core,
                "skill_tree": {"nodes": {"mining": {"mining_speed": 50}}},
            }),
            "PolarBlunk (Apple) total powder, Mithril 800K, Gemstone 200, Glacite 0",
        ),
    ] {
        assert_eq!(answer("!powder PolarBlunk", member), expected, "{label}");
    }
}

#[test]
fn powder_says_that_it_found_none() {
    let mithril = || json!({"mining_core": {"powder_mithril": 5}});
    for (command, member, expected) in [
        (
            "!powder PolarBlunk",
            json!({}),
            "No powder found for PolarBlunk (Apple).",
        ),
        (
            "!powder PolarBlunk",
            json!({"mining_core": {}}),
            "No powder found for PolarBlunk (Apple).",
        ),
        (
            "!powder PolarBlunk glacite",
            mithril(),
            "No Glacite powder found for PolarBlunk (Apple).",
        ),
        (
            "!powder PolarBlunk",
            mithril(),
            "PolarBlunk (Apple) total powder, Mithril 5, Gemstone 0, Glacite 0",
        ),
    ] {
        assert_eq!(answer(command, member), expected, "{command}");
    }
}

// A profile with the new layout, where each slot has another level of Core of the Mountain and
// another ability.
fn five_slots(selected: Value) -> Value {
    let mut nodes = json!({});
    let mut abilities = json!({});
    for (slot, level, ability) in [
        ("mining", 1, "mining_speed_boost"),
        ("mining_2", 2, "pickobulus"),
        ("mining_3", 3, "anomalous_desire"),
        ("mining_4", 4, "maniac_miner"),
        ("mining_5", 5, "sheer_force"),
    ] {
        nodes[slot] = json!({"core_of_the_mountain": level});
        abilities[slot] = ability.into();
    }
    json!({"skill_tree": {
        "experience": {"mining": 727_000},
        "nodes": nodes,
        "selected_ability": abilities,
        "selected_skill_tree_slot": selected,
    }})
}

// Level 8 needs 557,000 XP in all, and level 9 needs 847,000.
#[test]
fn hotm_shows_the_skill_tree_slot_in_use() {
    for (selected, tree) in [
        (json!(null), "Core of the Mountain 1, Mining Speed Boost"),
        (
            json!({"foraging": 3}),
            "Core of the Mountain 1, Mining Speed Boost",
        ),
        (
            json!({"mining": 1}),
            "Core of the Mountain 1, Mining Speed Boost",
        ),
        (json!({"mining": 2}), "Core of the Mountain 2, Pickobulus"),
        (
            json!({"mining": 3}),
            "Core of the Mountain 3, Anomalous Desire",
        ),
        (json!({"mining": 4}), "Core of the Mountain 4, Maniac Miner"),
        (json!({"mining": 5}), "Core of the Mountain 5, Sheer Force"),
    ] {
        assert_eq!(
            answer("!hotm PolarBlunk", five_slots(selected.clone())),
            format!("PolarBlunk (Apple) HotM 8, 120,000 XP to level 9, {tree}"),
            "{selected}"
        );
    }
}

#[test]
fn hotm_counts_the_level_from_the_experience() {
    for (experience, expected) in [
        (0, "HotM 1, 3,000 XP to level 2"),
        (2_999, "HotM 1, 1 XP to level 2"),
        (3_000, "HotM 2, 9,000 XP to level 3"),
        (12_000, "HotM 3, 25,000 XP to level 4"),
        (37_000, "HotM 4, 60,000 XP to level 5"),
        (97_000, "HotM 5, 100,000 XP to level 6"),
        (197_000, "HotM 6, 150,000 XP to level 7"),
        (347_000, "HotM 7, 210,000 XP to level 8"),
        (557_000, "HotM 8, 290,000 XP to level 9"),
        (847_000, "HotM 9, 400,000 XP to level 10"),
        (1_246_999, "HotM 9, 1 XP to level 10"),
        (1_247_000, "HotM 10"),
        (9_000_000, "HotM 10"),
    ] {
        let member = json!({"skill_tree": {"experience": {"mining": experience}}});
        assert_eq!(
            answer("!hotm PolarBlunk", member),
            format!("PolarBlunk (Apple) {expected}")
        );
    }
}

#[test]
fn hotm_leaves_the_ability_out_for_a_profile_from_before_the_skill_tree_slots() {
    let member = json!({"mining_core": {
        "experience": 727_000,
        "nodes": {"special_0": 7, "mining_speed": 50},
        "selected_pickaxe_ability": "pickobulus",
    }});
    assert_eq!(
        answer("!hotm PolarBlunk", member),
        "PolarBlunk (Apple) HotM 8, 120,000 XP to level 9, Core of the Mountain 7"
    );
}

#[test]
fn hotm_says_that_it_found_no_experience() {
    for member in [json!({}), json!({"mining_core": {}, "skill_tree": {}})] {
        assert_eq!(
            answer("!hotm PolarBlunk", member),
            "No HotM experience found for PolarBlunk (Apple)."
        );
    }
}

fn crystals(placed: [Option<u64>; 5]) -> Value {
    let mut crystals = json!({
        "jasper_crystal": {"state": "NOT_FOUND", "total_placed": 1},
        "ruby_crystal": {"state": "FOUND"},
    });
    let kinds = ["jade", "amber", "amethyst", "sapphire", "topaz"];
    for (kind, placed) in kinds.into_iter().zip(placed) {
        if let Some(placed) = placed {
            crystals[format!("{kind}_crystal")] = json!({"total_placed": placed});
        }
    }
    json!({
        "mining_core": {"crystals": crystals},
        "leveling": {"completions": {"NUCLEUS_RUNS": 50}},
    })
}

#[test]
fn nucleus_counts_the_runs_by_the_crystal_that_was_placed_least() {
    let none = "No Crystal Nucleus runs found for PolarBlunk (Apple).";
    for (member, expected) in [
        (
            crystals([Some(60), Some(59), Some(58), Some(61), Some(60)]),
            "PolarBlunk (Apple) 58 Crystal Nucleus runs",
        ),
        (
            crystals([Some(1); 5]),
            "PolarBlunk (Apple) 1 Crystal Nucleus run",
        ),
        (
            crystals([Some(1_234); 5]),
            "PolarBlunk (Apple) 1,234 Crystal Nucleus runs",
        ),
        (crystals([Some(3), Some(3), Some(3), Some(3), None]), none),
        (json!({"mining_core": {}}), none),
        (json!({}), none),
    ] {
        assert_eq!(answer("!nucleus PolarBlunk", member), expected);
    }
}

#[test]
fn corpses_shows_the_corpses_of_each_kind_and_the_mineshafts() {
    let none = "No corpses found for PolarBlunk (Apple).";
    for (data, expected) in [
        (
            json!({
                "corpses_looted": {"lapis": 120, "umber": 50, "tungsten": 30, "vanguard": 10},
                "mineshafts_entered": 95,
            }),
            "PolarBlunk (Apple) 210 corpses, Lapis 120, Umber 50, Tungsten 30, Vanguard 10, from 95 mineshafts",
        ),
        (
            json!({"corpses_looted": {"umber": 1}, "mineshafts_entered": 1}),
            "PolarBlunk (Apple) 1 corpse, Lapis 0, Umber 1, Tungsten 0, Vanguard 0, from 1 mineshaft",
        ),
        (
            json!({"corpses_looted": {"lapis": 1_200}, "mineshafts_entered": 1_100}),
            "PolarBlunk (Apple) 1,200 corpses, Lapis 1,200, Umber 0, Tungsten 0, Vanguard 0, from 1,100 mineshafts",
        ),
        (
            json!({"corpses_looted": {"lapis": 2}}),
            "PolarBlunk (Apple) 2 corpses, Lapis 2, Umber 0, Tungsten 0, Vanguard 0",
        ),
        (json!({"mineshafts_entered": 2}), none),
        (json!(null), none),
    ] {
        let member = json!({"glacite_player_data": data});
        assert_eq!(answer("!corpses PolarBlunk", member), expected);
    }
}

#[test]
fn the_bridge_channel_shows_the_player_and_the_result_in_bold() {
    let member = json!({
        "mining_core": {
            "powder_mithril": 1_000,
            "crystals": crystals([Some(58); 5])["mining_core"]["crystals"],
        },
        "skill_tree": five_slots(json!(null))["skill_tree"],
        "glacite_player_data": {"corpses_looted": {"lapis": 120}, "mineshafts_entered": 95},
    });
    for (command, expected) in [
        (
            "!powder PolarBlunk",
            "**PolarBlunk** (Apple) total powder, Mithril **1K**, Gemstone **0**, Glacite **0**",
        ),
        (
            "!hotm PolarBlunk",
            "**PolarBlunk** (Apple) HotM **8**, 120,000 XP to level 9, Core of the Mountain 1, Mining Speed Boost",
        ),
        (
            "!nucleus PolarBlunk",
            "**PolarBlunk** (Apple) **58** Crystal Nucleus runs",
        ),
        (
            "!corpses PolarBlunk",
            "**PolarBlunk** (Apple) **120** corpses, Lapis 120, Umber 0, Tungsten 0, Vanguard 0, from 95 mineshafts",
        ),
    ] {
        let (mut core, now) = ready_core_with(knows_steve());
        let mut actions = core.handle(discord("Alice", command), now);
        let name = Fetch::UuidOfName("polarblunk".into());
        actions.extend(core.handle(fetched(name, MOJANG_POLARBLUNK), now));
        let profiles = polarblunk_profiles(member.clone());
        actions.extend(core.handle(fetched(Fetch::Profiles(POLARBLUNK), &profiles), now));
        let actions = shown_over_time(&mut core, actions, now);
        assert_eq!(last_post(&actions), expected);
    }
}
