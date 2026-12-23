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

// Soopy never answers for a name that does not exist, so the corrected command cannot wait for it.
#[test]
fn a_corrected_soopy_command_replaces_the_one_that_waits() {
    let (mut core, now) = soopy_core();
    let at = |seconds| now + Duration::from_secs(seconds);
    let first = core.handle(steve_types("-nw poarblunk"), now);
    assert_eq!(asked(&first), ["Steve: nw poarblunk"]);
    let refused = core.handle(steve_types("-mayor"), at(2));
    assert_eq!(asked(&refused), [""; 0]);
    assert_eq!(sends(refused), []);
    let other = core.handle(alex_types("-nw"), at(2));
    assert_eq!(asked(&other), ["Alex: nw"]);

    let corrected = core.handle(steve_types("-nw polarblunk"), at(3));
    assert_eq!(asked(&corrected), ["Steve: nw polarblunk"]);
    // A different command does not replace it.
    let mayor = core.handle(steve_types("-mayor"), at(6));
    assert_eq!(asked(&mayor), ["Steve: mayor"]);
    let failed = fetched_with_limit(soopy("Steve", "nw poarblunk"), 500, "", None);
    assert_eq!(sends(core.handle(failed, at(10))), []);
    let body = r#"{"success":true,"raw":"polarblunk's networth: $1"}"#;
    let answered = core.handle(fetched(soopy("Steve", "nw polarblunk"), body), at(11));
    assert_eq!(
        sends_over_time(&mut core, answered, at(11)),
        [gc("Soopy: polarblunk's networth: $1")]
    );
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
