// How old an answer from Hypixel is. ready_core_with starts at 1700000002.
use serde_json::{Value, json};

use super::auto_ranks::{profile, rule};
use super::bold_lines::last_post;
use super::failed_reads::UNAVAILABLE;
use super::fun::steve_types;
use super::help_cards::card_for;
use super::join_requests::{NOT_LINKED, polarblunk_request, request_card};
use super::live_answers::{from_both, told};
use super::lookups::prefix_from;
use super::networth::{NO_PRICES, World, only_total};
use super::next_ranks::{answer_card, asked, member_start, start, with_guild_data};
use super::skyblock_lookups::MOJANG_POLARBLUNK;
use super::*;

const HOUR: Duration = Duration::from_secs(3600);

pub(super) fn polarblunk_profiles(member: Value) -> String {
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
fn a_profile_lookup_shows_data_from_5_minutes_on_in_the_bridge_channel_only() {
    const AGE: &str = "\n-# Updated <t:1700000002:R>.";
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
        for (side, later, age) in [(0, 299, ""), (0, 300, age), (1, 299, ""), (1, 300, age)] {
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
            for (seconds, age) in [(0, ""), (later, age)] {
                let asks = from_both(command).into_iter().nth(side).unwrap();
                let expected = (format!("gc {line}"), format!("{post}{age}"));
                let at = now + Duration::from_secs(seconds);
                assert_eq!(answer(asks, at), expected, "{command} {seconds}");
            }
        }
    }
}

// The lines under the heading on the card of a join request from PolarBlunk an hour after
// somebody looked them up, or without a lookup before when the read fails.
#[test]
fn the_card_of_a_join_request_shows_the_time_of_the_read_beside_the_link() {
    let member = json!({ "leveling": { "experience": 1234 } });
    let no_profile = json!({ "success": true, "profiles": null }).to_string();
    for (status, profiles, expected) in [
        (
            200,
            polarblunk_profiles(member),
            vec![
                "**SkyBlock level** · 12",
                "-# Not linked to a Discord account · Updated <t:1700000002:R>",
            ],
        ),
        (
            200,
            no_profile,
            vec![
                "**SkyBlock level** · no SkyBlock profile",
                "-# Not linked to a Discord account · Updated <t:1700000002:R>",
            ],
        ),
        (
            503,
            String::new(),
            vec![
                "**SkyBlock level** · not checked. The Hypixel API is not available. Try again later.",
                NOT_LINKED,
            ],
        ),
    ] {
        let (mut core, now) = ready_core_with(knows_steve());
        let mut last = Vec::new();
        for (event, at) in [
            (line("Guild > [VIP] Steve [Member]: !level PolarBlunk"), now),
            (polarblunk_request(), now + HOUR - Duration::from_secs(1)),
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
        let expected = request_card("PolarBlunk", &expected, "", true);
        assert_eq!(card.expect("a card").sections, expected.sections);
    }
}

// PolarBlunk and Steve share the profile and its museum. The world starts at 1700000003.
#[test]
fn a_bridge_channel_shows_the_time_of_the_older_of_the_two_answers() {
    // The museum status of the first read, who asks when, and the time of the read that shows.
    for (museum, first, then, seconds, read) in [
        // The profile is from the first read, and the museum from the second.
        (500, "PolarBlunk", "PolarBlunk", 300, Some(1_700_000_003)),
        // The museum is from the first read, and the profile of the other player from the second.
        (200, "Steve", "PolarBlunk", 300, Some(1_700_000_003)),
        // The museum does not come, and the profile is fresh.
        (500, "Steve", "PolarBlunk", 30, None),
    ] {
        let mut world = World::new();
        world.museum.0 = museum;
        let start = world.start;
        world.run(prefix_from(7, &format!("!nw {first}")), start);
        world.museum.0 = 200;
        let now = world.at(seconds);
        let (actions, _) = world.run(prefix_from(8, &format!("!nw {then}")), now);
        let shown = shown_over_time(&mut world.core, actions, now);
        let age = last_post(&shown).lines().nth(1).map(str::to_string);
        let expected = read.map(|read| format!("-# Updated <t:{read}:R>."));
        assert_eq!(age, expected, "{first} {then} {seconds}");
    }
}

// Discord takes three texts beside a large head, so the small line shares one with the time.
#[test]
fn the_small_line_of_an_answer_stands_apart_from_its_text() {
    let answer =
        "**PolarBlunk** (Apple) networth **12.4B**, purse 3.9B, bank 1B, personal bank 50M";
    // The answer waits a second for the player history.
    let time = "-# <t:1700000304:t>";
    for (timed, small) in [
        (false, "-# Updated <t:1700000003:R>.".to_string()),
        (true, format!("-# Updated <t:1700000003:R>.\n{time}")),
    ] {
        let settings = settings()
            .with_card_head(HeadSize::Large)
            .with_chat_time(timed);
        let mut world = World::with(settings);
        let start = world.start;
        world.run(steve_types("!nw PolarBlunk"), start);
        let now = world.at(300);
        let (actions, _) = world.run(steve_types("!nw PolarBlunk"), now);
        let shown = shown_over_time(&mut world.core, actions, now);
        let sections = (shown.iter().rev())
            .find_map(|action| match action {
                Action::PostChat(ChatPost {
                    lines: RelayedLines::Card(card),
                    ..
                }) => Some(&card.sections[1..]),
                _ => None,
            })
            .expect("a card");
        assert_eq!(sections, [answer.to_string(), small]);
    }
}

#[test]
fn a_networth_counts_the_age_of_its_data_when_the_calculation_ends() {
    for (ends, age) in [(299, None), (300, Some("-# Updated <t:1700000003:R>."))] {
        let mut world = World::new();
        let (start, asked, ends) = (world.start, world.at(299), world.at(ends));
        world.run(steve_types("!nw PolarBlunk"), start);
        let mut actions = world.core.handle(steve_types("!nw PolarBlunk"), asked);
        let (player, profile) = (actions.iter())
            .find_map(|action| match action {
                Action::CalculateNetworth {
                    player, profile, ..
                } => Some((*player, profile.clone())),
                _ => None,
            })
            .expect("a calculation");
        let total = Ok(only_total(1.0));
        actions.extend((world.core).handle(
            Event::NetworthCalculated {
                player,
                profile,
                total,
            },
            ends,
        ));
        let shown = shown_over_time(&mut world.core, actions, ends);
        assert_eq!(last_post(&shown).lines().nth(1), age);
    }
}

#[test]
fn an_answer_without_a_total_shows_its_age_only_for_what_the_profile_holds() {
    type Change = fn(&mut World);
    let cases: [(Change, &str); 4] = [
        (
            |world| world.member["inventory"] = json!({}),
            "PolarBlunk turned off the Inventory API on Apple.\n-# Updated <t:1700000003:R>.",
        ),
        (
            |world| world.total = Err(NetworthFailure::Undecodable),
            "PolarBlunk (Apple) has an item that Hybridge can't read, so the networth is not known.\n-# Updated <t:1700000003:R>.",
        ),
        (
            |world| world.total = Err(NetworthFailure::Other),
            "The networth of PolarBlunk could not be calculated. Try again later.",
        ),
        (|world| world.prices = 503, NO_PRICES),
    ];
    for (change, expected) in cases {
        let mut world = World::new();
        change(&mut world);
        let start = world.start;
        world.run(steve_types("!nw PolarBlunk"), start);
        let now = world.at(300);
        let (actions, _) = world.run(steve_types("!nw PolarBlunk"), now);
        let shown = shown_over_time(&mut world.core, actions, now);
        assert_eq!(last_post(&shown), expected);
    }
}

// with_guild_data ends 4 seconds after the start of the wall clock.
#[test]
fn nextrank_shows_the_time_of_its_own_read_once_that_is_old() {
    const LEVEL: &str = "**Alex**'s next rank is **Elite**.\n❌ SkyBlock level 200 (has **188**)";
    const DAYS: &str = "**Alex**'s next rank is **Elite**.\n❌ 300 days in the guild (has **231**)";
    let of_level = rule("Elite", None, None, Some(200));
    let of_days = rule("Elite", None, Some(300), None);
    let age = "\n---\n-# Updated <t:1700000004:R>.";
    for (label, elite, status, expected, age) in [
        ("a level rule", &of_level, 200, LEVEL.to_string(), age),
        (
            "a failed read",
            &of_level,
            503,
            format!(
                "**Alex**'s next rank is **Elite**.\n⚠️ SkyBlock level 200 (not checked). {UNAVAILABLE}"
            ),
            "",
        ),
        ("no profile read", &of_days, 200, DAYS.into(), ""),
    ] {
        let (mut core, now) = with_guild_data(start(vec![member_start(), elite.clone()]));
        // The second answer comes from the cache.
        for (at, age) in [(now, ""), (now + HOUR - Duration::from_secs(1), age)] {
            let mut actions = core.handle(asked("Alex"), at);
            let mut next = 0;
            while next < actions.len() {
                let answer = match &actions[next] {
                    Action::Fetch(fetch @ Fetch::Profiles(_)) => {
                        let body = profile(ALEX, 18_850);
                        Some(fetched_with_limit(fetch.clone(), status, &body, None))
                    }
                    _ => None,
                };
                actions.extend(answer.into_iter().flat_map(|event| core.handle(event, at)));
                next += 1;
            }
            let expected = format!("{expected}{age}");
            assert_eq!(whole_text(&answer_card(actions)), expected, "{label}");
        }
    }
}

#[test]
fn the_card_of_help_ends_with_the_notice_about_hypixel_only_without_a_word() {
    const NOTICE: &str =
        "-# Hybridge is not affiliated with Hypixel, and Hypixel does not endorse it.";
    assert!(
        card_for(settings(), "")
            .sections
            .join("\n")
            .ends_with(NOTICE)
    );
    for word in ["guild", "level", "config"] {
        let card = card_for(settings(), word);
        assert!(!card_text(&card).contains("affiliated"), "{word}");
    }
}
