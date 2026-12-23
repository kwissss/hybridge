use super::soopy::{alex_types, asked, soopy, soopy_core, soopy_on, steve_types};
use super::*;

#[test]
fn a_member_without_a_link_names_the_player() {
    for (typed, expected) in [
        ("-nw Refraction", "nw Refraction"),
        (
            "-skilllevel combat Refraction",
            "skilllevel combat Refraction",
        ),
        ("-mayor", "mayor"),
        ("-chevent", "chevent"),
        ("-bz enchanted diamond", "bazzar enchanted diamond"),
    ] {
        let (mut core, now) = settled_core_with(soopy_on());
        let actions = core.handle(discord("Alice", typed), now);
        assert_eq!(asked(&actions), [format!(": {expected}")], "{typed}");
    }
    for typed in ["-nw", "-nw current", "-skilllevel combat"] {
        let (mut core, now) = settled_core_with(soopy_on());
        let actions = core.handle(discord("Alice", typed), now);
        assert_eq!(asked(&actions), [""; 0], "{typed}");
        let hint =
            "Name a player, for example -nw PolarBlunk, or link your Minecraft account with /link.";
        assert_eq!(
            sends_over_time(&mut core, actions, now),
            [gc(&format!("Alice: {typed}")), gc(hint)]
        );
    }
}

// A player corrects a wrong name soon after the answer, but nobody can send Soopy a burst.
#[test]
fn the_next_soopy_command_of_a_player_waits_for_the_answer_and_three_seconds() {
    let (mut core, now) = soopy_core();
    let at = |seconds| now + Duration::from_secs(seconds);
    let first = core.handle(steve_types("-nw poarblunk"), now);
    assert_eq!(asked(&first), ["Steve: nw poarblunk"]);
    let refused = |core: &mut Core, typed: &str, seconds| {
        let actions = core.handle(steve_types(typed), at(seconds));
        assert_eq!(asked(&actions), [""; 0], "{typed} at {seconds}");
        assert_eq!(sends(actions), [], "{typed} at {seconds}");
    };
    refused(&mut core, "-nw", 5);
    core.handle(
        fetched_with_limit(soopy("Steve", "nw poarblunk"), 500, "", None),
        at(6),
    );
    refused(&mut core, "-mayor", 8);
    let other = core.handle(alex_types("-nw"), at(8));
    assert_eq!(asked(&other), ["Alex: nw"]);
    let again = core.handle(steve_types("-nw polarblunk"), at(9));
    assert_eq!(asked(&again), ["Steve: nw polarblunk"]);
}

#[test]
fn a_lookup_with_a_corrected_name_runs_after_three_seconds() {
    for command in ["level", "skills", "catacombs", "slayer"] {
        let (mut core, now) = ready_core_with(knows_steve());
        let mut fetches = |name: &str, seconds| {
            let at = now + Duration::from_secs(seconds);
            let actions = core.handle(steve_types(&format!("!{command} {name}")), at);
            actions.contains(&Action::Fetch(Fetch::UuidOfName(name.into())))
        };
        assert!(fetches("poarblunk", 0), "{command}");
        assert!(!fetches("polarblunk", 2), "{command}");
        assert!(fetches("polarblunk", 3), "{command}");
    }
}
