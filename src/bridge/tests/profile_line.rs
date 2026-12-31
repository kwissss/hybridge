// The main levels of a player in one line. The profiles are written by hand, with the experience
// for each level from the tables of the commands that show it.
use serde_json::{Value, json};

use super::answer_ages::polarblunk_profiles;
use super::fun::steve_types;
use super::me_in_commands::game_line;
use super::profile_facts::assert_answers;
use super::skyblock_lookups::{HYPIXEL_MEMBER_PROFILES, game_answer};
use super::worst_name_profiles::asks;
use super::worst_names::Row;
use super::*;

const SKILLS: [&str; 10] = [
    "FARMING",
    "MINING",
    "COMBAT",
    "FORAGING",
    "FISHING",
    "ENCHANTING",
    "ALCHEMY",
    "CARPENTRY",
    "TAMING",
    "HUNTING",
];

// Every skill has this experience.
fn member_with(skill: u64, dungeons: Value, slayers: [u64; 6]) -> Value {
    let skills: serde_json::Map<String, Value> = (SKILLS.iter())
        .map(|name| (format!("SKILL_{name}"), skill.into()))
        .collect();
    let names = ["zombie", "spider", "wolf", "enderman", "blaze", "vampire"];
    let bosses: serde_json::Map<String, Value> = (names.iter().zip(slayers))
        .map(|(name, xp)| (name.to_string(), json!({ "xp": xp })))
        .collect();
    json!({
        "leveling": {"experience": 31_204},
        "player_data": {"experience": skills},
        "dungeons": dungeons,
        "slayer": {"slayer_bosses": bosses},
        "accessory_bag_storage": {"highest_magical_power": 1_204},
        "skill_tree": {"experience": {"mining": 847_000}},
    })
}

fn dungeons(catacombs: u64, classes: [u64; 5]) -> Value {
    let [healer, mage, berserk, archer, tank] = classes.map(|xp| json!({ "experience": xp }));
    json!({
        "dungeon_types": {"catacombs": {"experience": catacombs}},
        "player_classes": {
            "healer": healer, "mage": mage, "berserk": berserk, "archer": archer, "tank": tank,
        },
    })
}

// Level 42 needs 85,559,640 experience and level 43 another 24,000,000. One class has level 42, and
// four have level 41.
fn steady() -> Value {
    member_with(
        47_472_425,
        dungeons(
            100_000_000,
            [85_559_640, 66_559_640, 66_559_640, 66_559_640, 66_559_640],
        ),
        [1_000_000, 400_000, 100_000, 100_000, 20_000, 2_400],
    )
}

fn without(member: &Value, fields: &[&str]) -> Value {
    let mut member = member.clone();
    for field in fields {
        member.as_object_mut().unwrap().remove(*field).unwrap();
    }
    member
}

const LEVEL: &str = "SkyBlock level **312**";
const SKILL_AVERAGE: &str = "skill average **48.0**";
const DUNGEONS: &str = "Catacombs **42.6**, class average **41.2**";
const SLAYERS: &str = "slayers **9/8/7/7/6/5**";
const POWER: &str = "**1,204** Accessory Power";
const HOTM: &str = "HotM **9**";

fn line_of(parts: &[&str]) -> String {
    format!("**PolarBlunk** (Apple) {}", parts.join(", "))
}

#[test]
fn sb_shows_the_main_levels_in_one_line() {
    let whole = line_of(&[LEVEL, SKILL_AVERAGE, DUNGEONS, SLAYERS, POWER, HOTM]);
    for command in ["sb", "stats"] {
        assert_answers(command, &steady(), &whole);
    }
    // the tree of a player who has not played since the update that moved it
    let mut old = without(&steady(), &["skill_tree"]);
    old["mining_core"] = json!({"experience": 847_000});
    assert_answers("sb", &old, &whole);
}

// The fixture has no Accessory Power and no HotM experience. The other tests of the fixture expect
// the same values from !level, !skills, !catacombs, and !slayer.
#[test]
fn sb_shows_what_the_other_commands_show() {
    assert_eq!(
        game_answer("!sb PolarBlunk", HYPIXEL_MEMBER_PROFILES),
        "PolarBlunk (Apple) SkyBlock level 552, skill average 55.7, Catacombs 40.3, class average \
         34.2, slayers 9/9/8/8/6/5"
    );
}

#[test]
fn sb_without_a_player_is_about_the_player_who_asks() {
    let line = game_line(knows_steve(), steve_types("!sb"));
    assert!(
        line.starts_with("Steve (Apple) SkyBlock level 552, "),
        "{line}"
    );
}

#[test]
fn sb_leaves_out_what_the_profile_does_not_show() {
    let whole = [LEVEL, SKILL_AVERAGE, DUNGEONS, SLAYERS, POWER, HOTM];
    for (at, field) in [
        "leveling",
        "player_data",
        "dungeons",
        "slayer",
        "accessory_bag_storage",
        "skill_tree",
    ]
    .into_iter()
    .enumerate()
    {
        let mut parts = whole.to_vec();
        parts.remove(at);
        assert_answers("sb", &without(&steady(), &[field]), &line_of(&parts));
    }
    let mut no_power = steady();
    no_power["accessory_bag_storage"]["highest_magical_power"] = 0.into();
    assert_answers(
        "sb",
        &no_power,
        &line_of(&[LEVEL, SKILL_AVERAGE, DUNGEONS, SLAYERS, HOTM]),
    );
}

#[test]
fn sb_of_a_profile_that_shows_nothing_says_which_api_is_off() {
    let off = "PolarBlunk turned off the Skills API on Apple.";
    assert_answers("sb", &json!({}), off);
}

// The levels of the dungeons have no end, and 9,999,999,999 experience is level 97.
pub(super) const PROFILE_LINE_ROWS: &[Row] = &[(
    "sb",
    |player| {
        let most = 9_999_999_999;
        let mut member = member_with(most, dungeons(most, [most; 5]), [123_456_789; 6]);
        member["leveling"]["experience"] = 123_400.into();
        member["accessory_bag_storage"]["highest_magical_power"] = 12_345.into();
        member["skill_tree"]["experience"]["mining"] = 1_247_000.into();
        let profiles = polarblunk_profiles(member).replace("Apple", "Pomegranate");
        let answer = fetched(Fetch::Profiles(POLARBLUNK), &profiles);
        asks(player, "!sb", vec![answer])
    },
    // Farming and Taming end at level 50 without their unlocks.
    &[
        "{player} (Pomegranate) SkyBlock level 1,234, skill average 53.7, Catacombs 97.1, class average 97.0, slayers 9/9/9/9/9/5, 12,345 Accessory Power, HotM 10",
    ],
)];
