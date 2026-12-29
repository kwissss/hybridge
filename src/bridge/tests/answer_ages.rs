// How old an answer from Hypixel is. ready_core_with starts at 1700000002.
use serde_json::{Value, json};

use super::help_cards::card_for;
use super::join_requests::{NOT_BANNED, NOT_LINKED, polarblunk_request, request_card};
use super::live_answers::{from_both, told};
use super::skyblock_lookups::MOJANG_POLARBLUNK;
use super::*;

const HOUR: Duration = Duration::from_secs(3600);

fn polarblunk_profiles(member: Value) -> String {
    json!({
        "success": true,
        "profiles": [{
            "cute_name": "Apple",
            "selected": true,
            "members": { POLARBLUNK.as_str(): member },
        }],
    })
    .to_string()
}

#[test]
fn a_profile_lookup_shows_the_time_of_the_read_in_the_bridge_channel_only() {
    const AGE: &str = "\n-# Read from Hypixel <t:1700000002:R>.";
    let level = || polarblunk_profiles(json!({ "leveling": { "experience": 1234 } }));
    let no_profile = json!({ "success": true, "profiles": null }).to_string();
    for (command, status, profiles, line, post, age) in [
        (
            "!level PolarBlunk",
            200,
            level(),
            "SkyBlock level for PolarBlunk (Apple): 12 | Total XP: 1,234 | XP for level 13: 66",
            r"SkyBlock level for **PolarBlunk** (Apple): **12** \| Total XP: 1,234 \| XP for level 13: 66",
            AGE,
        ),
        (
            "!skills PolarBlunk",
            200,
            level(),
            "PolarBlunk turned off the Skills API on Apple.",
            "PolarBlunk turned off the Skills API on Apple.",
            AGE,
        ),
        (
            "!level PolarBlunk",
            200,
            no_profile,
            "PolarBlunk has no SkyBlock profile.",
            "PolarBlunk has no SkyBlock profile.",
            AGE,
        ),
        (
            "!level PolarBlunk",
            503,
            String::new(),
            "The Hypixel API is not available. Try again later.",
            "The Hypixel API is not available. Try again later.",
            "",
        ),
    ] {
        for (asks, again) in from_both(command).into_iter().zip(from_both(command)) {
            let (mut core, now) = ready_core_with(knows_steve());
            let mut answer = |event: Event, at: Instant| {
                let mut actions = core.handle(event, at);
                for (fetch, status, body) in [
                    (
                        Fetch::UuidOfName("polarblunk".into()),
                        200,
                        MOJANG_POLARBLUNK,
                    ),
                    (Fetch::Profiles(POLARBLUNK), status, &profiles),
                ] {
                    if actions.contains(&Action::Fetch(fetch.clone())) {
                        let answer = fetched_with_limit(fetch, status, body, None);
                        actions.extend(core.handle(answer, at));
                    }
                }
                told(shown_over_time(&mut core, actions, at))
            };
            let expected = (format!("gc {line}"), format!("{post}{age}"));
            assert_eq!(answer(asks, now), expected, "{command}");
            // The kept answer has the time of its read.
            assert_eq!(answer(again, now + HOUR), expected, "{command}");
        }
    }
}

// The first section of the facts on the card of a join request from PolarBlunk an hour after
// somebody looked them up, or without a lookup before when the read fails.
#[test]
fn the_card_of_a_join_request_shows_the_time_of_the_read_under_what_hypixel_gave() {
    let member = json!({ "leveling": { "experience": 1234 } });
    let no_profile = json!({ "success": true, "profiles": null }).to_string();
    for (status, profiles, expected) in [
        (
            200,
            polarblunk_profiles(member),
            vec![
                "📈 SkyBlock level 12.",
                "Catacombs 0 · Slayers 0/0/0/0/0/0",
                "-# Read from Hypixel <t:1700000002:R>.",
            ],
        ),
        (
            200,
            no_profile,
            vec![
                "📈 Couldn't check the SkyBlock level. PolarBlunk has no SkyBlock profile.",
                "-# Read from Hypixel <t:1700000002:R>.",
            ],
        ),
        (
            503,
            String::new(),
            vec![
                "📈 Couldn't check the SkyBlock level. The Hypixel API is not available. Try again later.",
            ],
        ),
    ] {
        let (mut core, now) = ready_core_with(knows_steve());
        let mut last = Vec::new();
        for (event, at) in [
            (line("Guild > [VIP] Steve [Member]: !level PolarBlunk"), now),
            (polarblunk_request(), now + HOUR),
        ] {
            last = core.handle(event, at);
            for (fetch, status, body) in [
                (
                    Fetch::UuidOfName("polarblunk".into()),
                    200,
                    MOJANG_POLARBLUNK,
                ),
                (Fetch::Profiles(POLARBLUNK), status, &profiles),
            ] {
                if last.contains(&Action::Fetch(fetch.clone())) {
                    let answer = fetched_with_limit(fetch, status, body, None);
                    last.extend(core.handle(answer, at));
                }
            }
        }
        let card = last.into_iter().find_map(|action| match action {
            Action::Post {
                post: Post::Card { card, .. },
                ..
            } => Some(card),
            _ => None,
        });
        let facts: Vec<&str> = [NOT_LINKED, NOT_BANNED]
            .into_iter()
            .chain(expected)
            .collect();
        let expected = request_card("PolarBlunk", &facts, "", true);
        assert_eq!(card.expect("a card").sections, expected.sections);
    }
}

#[test]
fn the_card_of_help_ends_with_the_notice_about_hypixel_only_without_a_word() {
    const NOTICE: &str =
        "\n-# Hybridge is not affiliated with Hypixel, and Hypixel does not endorse it.";
    for soopy in [false, true] {
        let settings = || settings().with_soopy_commands(soopy);
        assert!(card_text(&card_for(settings(), "")).ends_with(NOTICE));
        for word in ["guild", "level", "config"] {
            let card = card_for(settings(), word);
            assert!(!card_text(&card).contains("affiliated"), "{word}");
        }
    }
}
