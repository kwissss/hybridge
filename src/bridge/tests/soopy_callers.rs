use super::soopy::{alex_types, asked, soopy, soopy_core, soopy_on, steve_types};
use super::*;

fn knows_refraction() -> Kept {
    Kept {
        player_names: player_links::directory_knows(&["Refraction"]),
        ..Kept::default()
    }
}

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
        let (mut core, now) = settled_core_with((soopy_on(), knows_refraction()));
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

fn mojang_asked(actions: &[Action], name: &str) -> bool {
    actions.contains(&Action::Fetch(Fetch::UuidOfName(name.into())))
}

// Soopy never answers for a name that does not exist.
#[test]
fn a_name_that_no_player_has_does_not_go_to_soopy() {
    let (mut core, now) = soopy_core();
    let at = |seconds| now + Duration::from_secs(seconds);
    let typed = core.handle(steve_types("-nw poarblunk"), now);
    assert!(mojang_asked(&typed, "poarblunk"), "{typed:?}");
    assert_eq!(asked(&typed), [""; 0]);
    let answered = core.handle(no_player("poarblunk"), at(1));
    assert_eq!(asked(&answered), [""; 0]);
    assert_eq!(
        sends_over_time(&mut core, answered, at(1)),
        [gc("No player is named poarblunk.")]
    );

    let corrected = core.handle(steve_types("-nw PolarBlunk x7f"), at(5));
    assert!(mojang_asked(&corrected, "polarblunk"), "{corrected:?}");
    let found = core.handle(player_links::mojang("PolarBlunk"), at(6));
    assert_eq!(asked(&found), ["Steve: nw PolarBlunk"]);
    // The directory knows the name now.
    let again = core.handle(steve_types("-sl combat polarblunk"), at(9));
    assert_eq!(asked(&again), ["Steve: skilllevel combat polarblunk"]);
}

#[test]
fn soopy_gets_an_unknown_name_while_mojang_does_not_answer() {
    let (mut core, now) = soopy_core();
    core.handle(steve_types("-nw PolarBlunk"), now);
    let failed = fetched_with_limit(Fetch::UuidOfName("polarblunk".into()), 400, "", None);
    let actions = core.handle(failed, now + Duration::from_secs(1));
    assert_eq!(asked(&actions), ["Steve: nw PolarBlunk"]);
}

#[test]
fn a_word_that_is_no_name_does_not_go_to_soopy() {
    let (mut core, now) = soopy_core();
    let actions = core.handle(steve_types("-nw a+b"), now);
    assert_eq!(asked(&actions), [""; 0]);
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [gc("That is not a valid player name.")]
    );
}

#[test]
fn a_corrected_soopy_command_replaces_the_one_that_waits() {
    let (mut core, now) = soopy_core();
    let at = |seconds| now + Duration::from_secs(seconds);
    // One waits for Mojang, and the next one for Soopy.
    core.handle(steve_types("-nw poarblunk"), now);
    let refused = core.handle(steve_types("-mayor"), at(2));
    assert_eq!(asked(&refused), [""; 0]);
    assert_eq!(sends(refused), []);
    let other = core.handle(alex_types("-nw"), at(2));
    assert_eq!(asked(&other), ["Alex: nw"]);
    let next = core.handle(steve_types("-nw Alex"), at(3));
    assert_eq!(asked(&next), ["Steve: nw Alex"]);
    let late = core.handle(no_player("poarblunk"), at(4));
    assert_eq!(sends(late), []);

    let corrected = core.handle(steve_types("-nw Refraction"), at(6));
    assert_eq!(asked(&corrected), ["Steve: nw Refraction"]);
    // A different command does not replace it.
    let mayor = core.handle(steve_types("-mayor"), at(9));
    assert_eq!(asked(&mayor), ["Steve: mayor"]);
    let failed = fetched_with_limit(soopy("Steve", "nw Alex"), 500, "", None);
    assert_eq!(sends(core.handle(failed, at(10))), []);
    let body = r#"{"success":true,"raw":"Refraction's networth: $1"}"#;
    let answered = core.handle(fetched(soopy("Steve", "nw Refraction"), body), at(11));
    assert_eq!(
        sends_over_time(&mut core, answered, at(11)),
        [gc("Soopy: Refraction's networth: $1")]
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

#[test]
fn a_name_that_mojang_holds_goes_to_soopy_after_three_seconds() {
    let (mut core, now) = soopy_core();
    let at = |seconds| now + Duration::from_secs(seconds);
    core.handle(steve_types("-nw PolarBlunk"), now);
    let throttled = fetched_with_limit(Fetch::UuidOfName("polarblunk".into()), 429, "", None);
    assert_eq!(asked(&core.handle(throttled, at(1))), [""; 0]);
    assert_eq!(asked(&core.handle(Event::Tick, at(2))), [""; 0]);
    let late = core.handle(Event::Tick, at(3));
    assert_eq!(asked(&late), ["Steve: nw PolarBlunk"]);
    assert_eq!(asked(&core.handle(Event::Tick, at(4))), [""; 0]);
}

// Hypixel treats a link in chat as advertising.
#[test]
fn a_link_of_soopy_goes_into_the_game_encoded() {
    let on = soopy_on().with_link_encoder(LinkEncoder::Placeholder);
    let (mut core, now) = settled_core_with((on, knows_refraction()));
    let command = "stathistory Refraction skill_combat";
    core.handle(discord("Alice", &format!("-{command}")), now);
    // captured 2026-12-23
    let body = r#"{"success":true,"msg":"[URL WAS HERE]","raw":"http://soopy.dev/img/49281736"}"#;
    let answered = core.handle(fetched(soopy("", command), body), now);
    let answered = shown_over_time(&mut core, answered, now);
    let shown = "Soopy: http://soopy.dev/img/49281736";
    let post = line_card_to(GUILD_CHANNEL, said_card("TIDEWATERRRRRRRR", GRAY, &[shown]));
    assert!(answered.contains(&post), "{answered:?}");
    let sent = sends(answered);
    assert_eq!(sent.last(), Some(&gc("Soopy: [link]")));
}

// "gc Soopy: ", 238 letters, and " [link]" make the 255 characters of a full line.
#[test]
fn an_answer_of_soopy_goes_into_the_game_filtered_once_and_with_its_link_whole() {
    let long = format!("{} http://soopy.dev/img/49281736", "a".repeat(238));
    let sent = ["EZ. ez! (ez)", &long].map(|raw| {
        let on = soopy_on().with_link_encoder(LinkEncoder::Placeholder);
        let (mut core, now) = settled_core_with((on, knows_refraction()));
        let command = "stathistory Refraction skill_combat";
        core.handle(discord("Alice", &format!("-{command}")), now);
        let body = format!(r#"{{"success":true,"raw":"{raw}"}}"#);
        let answered = core.handle(fetched(soopy("", command), &body), now);
        sends_over_time(&mut core, answered, now).pop()
    });
    let expected = [
        "Soopy: _EZ. _ez! (_ez)".to_string(),
        format!("Soopy: {} [link]", "a".repeat(238)),
    ];
    assert_eq!(sent, expected.map(|line| Some(gc(&line))));
}
