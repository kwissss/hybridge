// The lookup of a player's museum, which shares its requests with the networth. The answers are
// written by hand.
use serde_json::{Value, json};

use super::fun::steve_types;
use super::guild_keys::APPLICATION;
use super::live_answers::told;
use super::lookups::{answers, prefix_from, uuid};
use super::networth::{World, museums, only_total, profile_id};
use super::networth_profiles::{self as named, APPLE_ID, PEAR_ID};
use super::request_causes::{lines, player};
use super::worst_name_profiles::asks;
use super::worst_names::{Asked, Row};
use super::*;

const LINE: &str = "PolarBlunk (Apple) donated 312 items to the museum, worth 4.2B.";

// What a member donated, with this many items.
fn donated(items: usize, value: Value) -> Value {
    let items: serde_json::Map<String, Value> = (0..items)
        .map(|index| (format!("ITEM_{index}"), json!({"donated_time": 1})))
        .collect();
    json!({
        "value": value,
        "appraisal": true,
        "items": items,
        "special": [{"donated_time": 1}, {"donated_time": 2}],
    })
}

fn of_polarblunk(museum: Value) -> Value {
    museums(json!({ POLARBLUNK.as_str(): museum }))
}

fn world() -> World {
    let mut world = World::new();
    world.museum.1 = of_polarblunk(donated(312, json!(4_200_000_000_u64)));
    world
}

// The line in the game, the text in the bridge channel, and the requests.
fn asked(world: &mut World, asks: Event, seconds: u64) -> (String, String, Vec<Fetch>) {
    let now = world.at(seconds);
    let (actions, requests) = world.run(asks, now);
    let (line, post) = told(shown_over_time(&mut world.core, actions, now));
    (line.strip_prefix("gc ").unwrap().into(), post, requests)
}

#[test]
fn museum_shows_the_donated_items_and_their_value() {
    let none = "PolarBlunk (Apple) has donated no items to the museum.";
    for (museum, expected) in [
        (
            donated(312, json!(4_200_000_000_u64)),
            "**PolarBlunk** (Apple) donated **312** items to the museum, worth **4.2B**.",
        ),
        (
            donated(1_234, json!(675_000.4)),
            "**PolarBlunk** (Apple) donated **1,234** items to the museum, worth **675K**.",
        ),
        (
            donated(1, json!(100)),
            "**PolarBlunk** (Apple) donated **1** item to the museum, worth **100**.",
        ),
        (donated(0, json!(0)), none),
    ] {
        for asks in [
            steve_types("!museum PolarBlunk"),
            prefix_from(7, "!museum PolarBlunk"),
        ] {
            let mut world = World::new();
            world.museum.1 = of_polarblunk(museum.clone());
            let (line, post, requests) = asked(&mut world, asks, 0);
            assert_eq!(post, expected);
            assert_eq!(line, expected.replace("**", ""));
            assert_eq!(
                requests,
                [
                    uuid("polarblunk"),
                    Fetch::Profiles(POLARBLUNK),
                    Fetch::Museum(profile_id()),
                ]
            );
        }
    }
}

#[test]
fn a_museum_that_is_hidden_or_was_never_used_is_not_found() {
    // Hypixel gives the museums of the others in the co-op.
    let others = museums(json!({ STEVE.as_str(): donated(5, json!(100)) }));
    for body in [others, museums(json!({}))] {
        for asks in [
            steve_types("!museum PolarBlunk"),
            prefix_from(7, "!museum PolarBlunk"),
        ] {
            let mut world = World::new();
            world.museum.1 = body.clone();
            let (line, post, _) = asked(&mut world, asks, 0);
            let expected =
                "No museum found for PolarBlunk (Apple). They never used it, or its API is off.";
            assert_eq!((line.as_str(), post.as_str()), (expected, expected));
        }
    }
}

#[test]
fn a_profile_name_gives_the_museum_of_that_profile() {
    for (command, id, expected) in [
        ("!museum PolarBlunk", APPLE_ID, "Apple"),
        ("!museum PolarBlunk pear", PEAR_ID, "Pear"),
    ] {
        let mut world = named::World::new();
        world.asks(command);
        world.player_is_known();
        world.profiles_come(&[named::apple(), named::pear()]);
        let body = of_polarblunk(donated(2, json!(5_000)));
        world.answer(named::museum(id), &body.to_string());
        let line = format!("PolarBlunk ({expected}) donated 2 items to the museum, worth 5K.");
        assert_eq!(world.lines(), [gc(&line)]);
    }
    let mut world = named::World::new();
    world.asks("!museum PolarBlunk lime");
    world.player_is_known();
    world.profiles_come(&[named::apple(), named::pear()]);
    let expected = "PolarBlunk has no profile Lime, only Apple and Pear.";
    assert_eq!(world.lines(), [gc(expected)]);
}

#[test]
fn a_museum_right_after_the_networth_sends_no_second_request() {
    for (first, second, requests) in [
        ("!nw PolarBlunk", "!museum PolarBlunk", vec![]),
        (
            "!museum PolarBlunk",
            "!nw PolarBlunk",
            vec![Fetch::NetworthPrices, Fetch::NetworthItems],
        ),
    ] {
        let mut world = world();
        let (_, _, before) = asked(&mut world, prefix_from(7, first), 0);
        assert!(before.contains(&Fetch::Museum(profile_id())), "{before:?}");
        let (line, _, after) = asked(&mut world, prefix_from(8, second), 1);
        assert_eq!(after, requests, "{second}");
        if second.starts_with("!museum") {
            assert_eq!(line, LINE);
        } else {
            assert!(!line.contains("museum"), "{line}");
        }
    }
}

#[test]
fn members_who_ask_for_one_museum_share_the_request() {
    let mut world = world();
    let now = world.start;
    let mut actions = world.core.handle(prefix_from(7, "!museum PolarBlunk"), now);
    let asks = [(8, "!museum PolarBlunk"), (9, "!nw PolarBlunk")];
    for (user, command) in asks {
        actions.extend(world.core.handle(prefix_from(user, command), now));
    }
    let (answered, requests) = world.run(world.response(&uuid("polarblunk")), now);
    actions.extend(answered);
    let museum = Fetch::Museum(profile_id());
    let reads = requests.iter().filter(|fetch| **fetch == museum).count();
    assert_eq!(reads, 1, "{requests:?}");
    let sent = answers(&mut world.core, actions, now);
    let shown = sent.iter().filter(|action| **action == gc(LINE)).count();
    assert_eq!((sent.len(), shown), (3, 2), "{sent:?}");
}

#[test]
fn both_requests_of_museum_name_the_command() {
    let mut world = world();
    let (actions, _) = world.run(steve_types("!museum PolarBlunk"), world.start);
    assert_eq!(
        lines(&actions),
        [
            ("profiles", APPLICATION, "museum", player("Steve")),
            ("museum", APPLICATION, "museum", player("Steve")),
        ]
    );
}

#[test]
fn a_failed_read_says_so_and_pauses_the_next_one_for_a_minute() {
    const FAILED: &str = "The Hypixel API is not available. Try again later.";
    for asks in [steve_types, |typed: &str| prefix_from(7, typed)] {
        let mut world = world();
        for (seconds, status, command, expected, read) in [
            (0, 503, "!museum PolarBlunk", FAILED, true),
            (50, 200, "!museum PolarBlunk", FAILED, false),
            (55, 200, "!nw PolarBlunk", "museum not available", false),
            (60, 503, "!nw PolarBlunk", "museum not available", true),
            (110, 200, "!museum PolarBlunk", FAILED, false),
            (120, 200, "!museum PolarBlunk", LINE, true),
        ] {
            world.museum.0 = status;
            let (line, _, requests) = asked(&mut world, asks(command), seconds);
            assert!(line.ends_with(expected), "{seconds}: {line}");
            let museum = requests.contains(&Fetch::Museum(profile_id()));
            assert_eq!(museum, read, "{seconds}");
        }
    }
}

// The museum counts for an hour, and the calculation can still run when a new read fails.
#[test]
fn a_failed_museum_changes_nothing_in_a_networth_that_has_its_museum() {
    let mut world = world();
    let now = world.start;
    world.run(prefix_from(7, "!museum PolarBlunk"), now);
    let mut actions = world.core.handle(prefix_from(8, "!nw PolarBlunk"), now);
    for table in [Fetch::NetworthPrices, Fetch::NetworthItems] {
        actions.extend(world.core.handle(fetched(table, ""), now));
    }
    let calculates = |action: &Action| matches!(action, Action::CalculateNetworth { .. });
    assert!(actions.iter().any(calculates), "{actions:?}");
    world.museum.0 = 503;
    let later = world.at(3600);
    let (answer, _) = world.run(prefix_from(9, "!museum PolarBlunk"), later);
    shown_over_time(&mut world.core, answer, later);
    let later = world.at(3610);
    let total = Event::NetworthCalculated {
        player: POLARBLUNK,
        profile: "Apple".into(),
        total: Ok(only_total(1_000_000.0)),
    };
    let calculated = world.core.handle(total, later);
    let (line, _) = told(shown_over_time(&mut world.core, calculated, later));
    assert!(line.ends_with("personal bank 50M"), "{line}");
}

// Steve shares the profile and its museum. The world starts at 1700000003.
#[test]
fn a_bridge_channel_shows_the_time_of_the_older_of_the_two_answers() {
    for (first, status) in [("!museum PolarBlunk", 503), ("!museum Steve", 200)] {
        let mut world = world();
        world.museum.0 = status;
        asked(&mut world, prefix_from(7, first), 0);
        world.museum.0 = 200;
        for (seconds, age) in [(299, ""), (300, "\n-# Updated <t:1700000003:R>.")] {
            // Each member has a cooldown of their own.
            let asks = prefix_from(seconds, "!museum PolarBlunk");
            let (line, post, _) = asked(&mut world, asks, seconds);
            assert_eq!(line, LINE, "{first} {seconds}");
            assert_eq!(post.replace("**", ""), format!("{LINE}{age}"), "{first}");
        }
    }
}

fn asks_with_longest_values(player: &str) -> Asked {
    let profiles = json!({"success": true, "profiles": [{
        "profile_id": PEAR_ID,
        "cute_name": "Pomegranate",
        "selected": true,
        "members": { POLARBLUNK.as_str(): {} },
    }]});
    let museum = of_polarblunk(donated(9_999, json!(999_900_000_000_u64)));
    let answers = vec![
        fetched(Fetch::Profiles(POLARBLUNK), &profiles.to_string()),
        fetched(named::museum(PEAR_ID), &museum.to_string()),
    ];
    asks(player, "!museum", answers)
}

pub(super) const MUSEUM_ROWS: &[Row] = &[(
    "museum",
    asks_with_longest_values,
    &["{player} (Pomegranate) donated 9,999 items to the museum, worth 999.9B."],
)];
