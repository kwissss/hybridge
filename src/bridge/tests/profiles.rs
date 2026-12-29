// The list of a player's profiles. The profiles are written by hand.
use serde_json::{Value, json};

use super::bold_lines::last_post;
use super::skyblock_lookups::{MOJANG_POLARBLUNK, game_answer, game_answer_about};
use super::*;

// PolarBlunk's own part of a profile with this SkyBlock level.
pub(super) fn profile(name: &str, level: u64) -> Value {
    let member = json!({ "leveling": { "experience": level * 100 + 99 } });
    json!({
        "cute_name": name,
        "selected": false,
        "members": { POLARBLUNK.as_str(): member },
    })
}

pub(super) fn selected(mut profile: Value) -> Value {
    profile["selected"] = true.into();
    profile
}

fn mode(mut profile: Value, mode: &str) -> Value {
    profile["game_mode"] = mode.into();
    profile
}

pub(super) fn left(mut profile: Value) -> Value {
    profile["members"][POLARBLUNK.as_str()]["profile"] =
        json!({ "deletion_notice": { "timestamp": 1 } });
    profile
}

pub(super) fn body(profiles: &[Value]) -> String {
    json!({ "success": true, "profiles": profiles }).to_string()
}

fn answer(profiles: &[Value]) -> String {
    game_answer("!profiles PolarBlunk", &body(profiles))
}

#[test]
fn profiles_lists_the_selected_one_first_and_then_the_highest_level() {
    let apple = || selected(profile("Apple", 312));
    for (label, profiles, expected) in [
        ("one", vec![apple()], "PolarBlunk has Apple 312 (selected)"),
        (
            "several, where the selected one has not the highest level",
            vec![
                profile("Lime", 12),
                apple(),
                profile("Kiwi", 145),
                profile("Pear", 400),
            ],
            "PolarBlunk has Apple 312 (selected), Pear 400, Kiwi 145, Lime 12",
        ),
        (
            "each mode",
            vec![
                mode(apple(), "ironman"),
                mode(profile("Lime", 12), "island"),
                mode(profile("Kiwi", 3), "bingo"),
                mode(profile("Pear", 1), "new_mode"),
            ],
            "PolarBlunk has Apple 312 (selected, Ironman), Lime 12 (Stranded), Kiwi 3 (Bingo), Pear 1",
        ),
        (
            "one that the player left",
            vec![left(profile("Pear", 400)), profile("Lime", 12), apple()],
            "PolarBlunk has Apple 312 (selected), Lime 12",
        ),
        (
            "the selected one, which the player left",
            vec![left(apple()), profile("Lime", 12), profile("Pear", 145)],
            "PolarBlunk has Pear 145, Lime 12",
        ),
        (
            "all of them left",
            vec![left(apple())],
            "PolarBlunk has no SkyBlock profile.",
        ),
        ("none", vec![], "PolarBlunk has no SkyBlock profile."),
    ] {
        assert_eq!(answer(&profiles), expected, "{label}");
    }
}

#[test]
fn a_profile_without_a_level_counts_as_level_0() {
    let mut empty = profile("Pear", 1);
    empty["members"][POLARBLUNK.as_str()] = json!({});
    assert_eq!(
        answer(&[empty, selected(profile("Apple", 1_234))]),
        "PolarBlunk has Apple 1,234 (selected), Pear 0"
    );
}

#[test]
fn the_bridge_channel_shows_a_heading_and_one_profile_on_each_line() {
    let apple = || mode(selected(profile("Apple", 312)), "ironman");
    for (profiles, expected) in [
        (
            vec![
                apple(),
                profile("Pear", 145),
                mode(profile("Lime", 12), "island"),
            ],
            "**PolarBlunk** has 3 profiles\n\
             Apple **312** (selected, Ironman)\n\
             Pear **145**\n\
             Lime **12** (Stranded)",
        ),
        (
            vec![apple()],
            "**PolarBlunk** has 1 profile\nApple **312** (selected, Ironman)",
        ),
    ] {
        let (mut core, now) = ready_core_with(knows_steve());
        let mut actions = core.handle(discord("Alice", "!profiles PolarBlunk"), now);
        let name = Fetch::UuidOfName("polarblunk".into());
        actions.extend(core.handle(fetched(name, MOJANG_POLARBLUNK), now));
        let profiles = fetched(Fetch::Profiles(POLARBLUNK), &body(&profiles));
        actions.extend(core.handle(profiles, now));
        let shown = shown_over_time(&mut core, actions, now);
        assert_eq!(last_post(&shown), expected);
    }
}

// The profiles with the longest names. A player has at most 6, of which the last one is for Bingo
// (hypixelskyblock.minecraft.wiki/w/Profile, read on 2026-12-29).
pub(super) fn most_profiles() -> String {
    body(&[
        mode(selected(profile("Pomegranate", 999)), "ironman"),
        mode(profile("Strawberry", 998), "island"),
        mode(profile("Watermelon", 997), "island"),
        mode(profile("Blueberry", 996), "island"),
        mode(profile("Pineapple", 995), "island"),
        mode(profile("Raspberry", 994), "bingo"),
    ])
}

#[test]
fn the_longest_line_of_profiles_fits_in_the_game() {
    let name = "WWWWWWWWWWWWWWWW";
    let mojang = MOJANG_POLARBLUNK.replace("PolarBlunk", name);
    let command = format!("!profiles {name}");
    let line = game_answer_about("wwwwwwwwwwwwwwww", &mojang, &command, &most_profiles());
    assert_eq!(
        line,
        "WWWWWWWWWWWWWWWW has Pomegranate 999 (selected, Ironman), Strawberry 998 (Stranded), Watermelon 997 (Stranded), Blueberry 996 (Stranded), Pineapple 995 (Stranded), Raspberry 994 (Bingo)"
    );
    // The game gets "gc " in front of the line.
    assert!(line.len() <= 252);
}
