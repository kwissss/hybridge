// The level with overflow of a skill at its highest level. The totals past level 60 are added up by
// hand from the steps of issue #565.
use serde_json::{Value, json};

use super::answer_ages::polarblunk_profiles;
use super::live_answers::from_both;
use super::skyblock_lookups::told_lookup;
use super::*;

fn with_experience(skill: &str, experience: u64) -> Value {
    let key = format!("SKILL_{}", skill.to_uppercase());
    json!({"player_data": {"experience": {key: experience}}})
}

// The line in the game, and the text in the bridge channel.
fn shown_for(asks: Event, member: &Value) -> (String, String) {
    let (mut core, now) = settled_core_with(knows_steve());
    told_lookup(&mut core, asks, &polarblunk_profiles(member.clone()), now)
}

// The level in the line of the game, which the bridge channel has in bold and without small text.
fn level_of(skill: &str, member: &Value) -> String {
    let asks = discord("Alice", &format!("!skills PolarBlunk {skill}"));
    let (line, post) = shown_for(asks, member);
    let (_, rest) = line.split_once("(Apple): ").unwrap();
    let (level, _) = rest.split_once(" | ").unwrap();
    assert!(post.contains(&format!("(Apple): **{level}** ")), "{post}");
    assert!(!post.contains("-# "), "{post}");
    level.into()
}

#[test]
fn a_skill_at_its_highest_level_counts_on_past_it() {
    for (skill, experience, level) in [
        ("fishing", 55_172_424, "49"),
        ("fishing", 55_172_425, "50"),
        ("fishing", 59_472_424, "50.9"),
        ("fishing", 59_472_425, "51"),
        ("foraging", 91_572_424, "56"),
        ("foraging", 91_572_425, "57"),
        ("foraging", 151_672_425, "64.6"),
        ("mining", 111_672_424, "59"),
        ("fishing", 111_672_424, "59.9"),
        ("mining", 111_672_425, "60"),
        ("mining", 119_272_424, "60.9"),
        ("mining", 119_272_425, "61"),
        ("mining", 151_672_425, "64.6"),
        ("mining", 228_272_424, "70.9"),
        ("mining", 228_272_425, "71"),
        ("mining", 243_072_424, "71.9"),
        ("mining", 243_072_425, "72"),
        ("mining", 430_272_424, "80.9"),
        ("mining", 430_272_425, "81"),
        ("mining", 458_272_424, "81.9"),
        ("mining", 458_272_425, "82"),
        ("mining", 818_272_425, "91"),
        ("mining", 872_672_424, "91.9"),
        ("mining", 872_672_425, "92"),
    ] {
        let found = level_of(skill, &with_experience(skill, experience));
        assert_eq!(found, level, "{skill} {experience}");
    }
}

#[test]
fn farming_and_taming_count_on_once_every_level_is_unlocked() {
    let mut member = with_experience("farming", 151_672_425);
    member["jacobs_contest"]["perks"]["farming_level_cap"] = 10.into();
    assert_eq!(level_of("farming", &member), "64.6");
    let mut member = with_experience("taming", 151_672_425);
    let pets: Vec<String> = (0..10).map(|pet| format!("PET_{pet}")).collect();
    member["pets_data"]["pet_care"]["pet_types_sacrificed"] = json!(pets);
    assert_eq!(level_of("taming", &member), "64.6");
}

#[test]
fn a_skill_with_locked_levels_stays_at_the_level_that_the_player_unlocked() {
    // Level 50 needs 55,172,425 XP, and level 53 needs 68,972,425.
    let mut farming = with_experience("farming", 72_000_000);
    assert_eq!(level_of("farming", &farming), "50");
    farming["jacobs_contest"]["perks"]["farming_level_cap"] = 3.into();
    assert_eq!(level_of("farming", &farming), "53");
    let taming = with_experience("taming", 151_672_425);
    assert_eq!(level_of("taming", &taming), "50");
}

#[test]
fn the_level_with_overflow_shows_only_for_one_skill() {
    let member = with_experience("mining", 151_672_425);
    for (command, line, post) in [
        (
            "!skills PolarBlunk mining",
            "gc Mining level for PolarBlunk (Apple): 64.6 | Total XP: 151,672,425 | Overflow XP: 40,000,000",
            "Mining level for **PolarBlunk** (Apple): **64.6** \\| Total XP: 151,672,425 \\| Overflow XP: 40,000,000",
        ),
        (
            "!skills PolarBlunk fishing",
            "gc Fishing level for PolarBlunk (Apple): 0 | Total XP: 0 | XP for level 1: 50",
            "Fishing level for **PolarBlunk** (Apple): **0** \\| Total XP: 0 \\| XP for level 1: 50",
        ),
        (
            "!skills PolarBlunk",
            "gc PolarBlunk (Apple) skill average 6.0, Farming 0, Mining 60, Combat 0, Foraging 0, Fishing 0, Enchanting 0, Alchemy 0, Carpentry 0, Taming 0, Hunting 0",
            "**PolarBlunk** (Apple) skill average **6.0**, Farming 0, Mining 60, Combat 0, Foraging 0, Fishing 0, Enchanting 0, Alchemy 0, Carpentry 0, Taming 0, Hunting 0",
        ),
    ] {
        for asks in from_both(command) {
            assert_eq!(shown_for(asks, &member), (line.into(), post.into()));
        }
    }
}
