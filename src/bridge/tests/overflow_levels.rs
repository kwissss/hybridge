// The level with overflow of a skill at its highest level. The totals past level 60 are added up by
// hand from the steps of issue #565.
use serde_json::{Value, json};

use super::answer_ages::polarblunk_profiles;
use super::live_answers::{from_both, told};
use super::skyblock_lookups::MOJANG_POLARBLUNK;
use super::*;

fn with_experience(skill: &str, experience: u64) -> Value {
    let key = format!("SKILL_{}", skill.to_uppercase());
    json!({"player_data": {"experience": {key: experience}}})
}

// The line in the game, and the text in the bridge channel.
fn shown_for(asks: Event, member: &Value) -> (String, String) {
    let (mut core, now) = settled_core_with(knows_steve());
    let mut actions = core.handle(asks, now);
    let name = Fetch::UuidOfName("polarblunk".into());
    actions.extend(core.handle(fetched(name, MOJANG_POLARBLUNK), now));
    let profiles = polarblunk_profiles(member.clone());
    actions.extend(core.handle(fetched(Fetch::Profiles(POLARBLUNK), &profiles), now));
    told(shown_over_time(&mut core, actions, now))
}

// The small text under the answer, or None without one.
fn small_text(skill: &str, experience: u64) -> Option<String> {
    let asks = discord("Alice", &format!("!skills PolarBlunk {skill}"));
    let (_, post) = shown_for(asks, &with_experience(skill, experience));
    post.split_once("\n-# ").map(|(_, small)| small.into())
}

#[test]
fn a_skill_at_its_highest_level_shows_its_level_with_overflow() {
    for (skill, experience, level) in [
        ("fishing", 55_172_424, None),
        ("fishing", 55_172_425, Some("50")),
        ("fishing", 59_472_424, Some("50.9")),
        ("fishing", 59_472_425, Some("51")),
        // Farming and Taming without an unlock.
        ("farming", 55_172_425, Some("50")),
        ("taming", 55_172_425, Some("50")),
        ("foraging", 91_572_424, None),
        ("foraging", 91_572_425, Some("57")),
        ("mining", 111_672_424, None),
        ("fishing", 111_672_424, Some("59.9")),
        ("mining", 111_672_425, Some("60")),
        ("mining", 119_272_424, Some("60.9")),
        ("mining", 119_272_425, Some("61")),
        ("mining", 151_672_425, Some("64.6")),
        ("mining", 228_272_424, Some("70.9")),
        ("mining", 228_272_425, Some("71")),
        ("mining", 243_072_424, Some("71.9")),
        ("mining", 243_072_425, Some("72")),
        ("mining", 430_272_424, Some("80.9")),
        ("mining", 430_272_425, Some("81")),
        ("mining", 458_272_424, Some("81.9")),
        ("mining", 458_272_425, Some("82")),
        ("mining", 818_272_425, Some("91")),
        ("mining", 872_672_424, Some("91.9")),
        ("mining", 872_672_425, Some("92")),
    ] {
        assert_eq!(
            small_text(skill, experience),
            level.map(|level| format!("Level {level} with overflow")),
            "{skill} {experience}"
        );
    }
}

#[test]
fn a_skill_counts_from_the_cap_that_the_player_unlocked() {
    let mut member = with_experience("farming", 72_000_000);
    member["jacobs_contest"]["perks"]["farming_level_cap"] = 3.into();
    let (_, post) = shown_for(discord("Alice", "!skills PolarBlunk farming"), &member);
    // Level 53 needs 68,972,425 XP, and level 54 needs 5,200,000 more.
    assert_eq!(
        post,
        "Farming level for **PolarBlunk** (Apple): **53** \\| Total XP: 72,000,000 \\| Overflow XP: 3,027,575\n\
         -# Level 53.5 with overflow"
    );
}

#[test]
fn the_level_with_overflow_shows_only_in_the_bridge_channel_and_for_one_skill() {
    let member = with_experience("mining", 151_672_425);
    for (command, line, post) in [
        (
            "!skills PolarBlunk mining",
            "gc Mining level for PolarBlunk (Apple): 60 | Total XP: 151,672,425 | Overflow XP: 40,000,000",
            "Mining level for **PolarBlunk** (Apple): **60** \\| Total XP: 151,672,425 \\| Overflow XP: 40,000,000\n\
             -# Level 64.6 with overflow",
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
