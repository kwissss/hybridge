// !garden, whose answer needs the profiles of the player and then the Garden of one of them. The
// profiles and the Gardens are written by hand.
use serde_json::{Value, json};

use super::guild_key_refusals::{INVALID, OUTSIDE, refused};
use super::guild_keys::{APPLICATION, GUILD, keys, sent, steve_in_the_guild};
use super::live_answers::{from_both, told};
use super::lookups::{answered, answers, prefix_from};
use super::profiles::{body, profile, selected};
use super::rejected_keys::API_KEY_REFUSED;
use super::request_causes::{lines, member};
use super::*;

const APPLE_ID: &str = "11111111-1111-1111-1111-111111111111";
const PEAR_ID: &str = "22222222-2222-2222-2222-222222222222";
const APPLE: &str = "PolarBlunk (Apple) Garden level 12, 1,480 visitors served, 84 unique visitors";
const NO_GARDEN: &str = r#"{"success":false,"cause":"No result was found"}"#;
const UNAVAILABLE: &str = "The Hypixel API is not available. Try again later.";
const HOUR: u64 = 3600;

pub(super) fn garden_of(id: &str) -> Fetch {
    Fetch::Garden(ProfileId::parse(id).unwrap())
}

pub(super) fn garden(experience: u64, visitors: u64, unique: u64) -> String {
    json!({"success": true, "garden": {
        "garden_experience": experience,
        "commission_data": {"total_completed": visitors, "unique_npcs_served": unique},
    }})
    .to_string()
}

fn with_id(mut profile: Value, id: &str) -> Value {
    profile["profile_id"] = id.into();
    profile
}

// PolarBlunk and Steve share the selected Apple, and PolarBlunk also has Pear.
struct World {
    core: Core,
    start: Instant,
    // The status and the body of the answer about each Garden.
    apple: (u16, String),
    pear: (u16, String),
    // Each member has a cooldown of their own.
    asked: u64,
}

impl World {
    fn new() -> Self {
        Self::with(settings())
    }

    fn with(settings: Settings) -> Self {
        let (core, start) = steve_in_the_guild(settings);
        Self {
            core,
            start,
            apple: (200, garden(30_120, 1_480, 84)),
            pear: (200, garden(70, 1, 1)),
            asked: 0,
        }
    }

    fn at(&self, seconds: u64) -> Instant {
        self.start + Duration::from_secs(seconds)
    }

    fn response(&self, fetch: &Fetch) -> Event {
        if let Fetch::Profiles(_) = fetch {
            let mut apple = with_id(selected(profile("Apple", 1)), APPLE_ID);
            apple["members"][STEVE.as_str()] = json!({});
            let pear = with_id(profile("Pear", 1), PEAR_ID);
            return fetched(fetch.clone(), &body(&[apple, pear]));
        }
        let (status, body) = if *fetch == garden_of(APPLE_ID) {
            &self.apple
        } else {
            assert_eq!(*fetch, garden_of(PEAR_ID));
            &self.pear
        };
        answered(fetch.clone(), *status, body)
    }

    // The actions after the question, and after the answer to each request that follows.
    fn run(&mut self, question: Event, now: Instant) -> Vec<Action> {
        let mut actions = self.core.handle(question, now);
        let mut at = 0;
        while at < actions.len() {
            if let Action::Fetch(fetch) = &actions[at] {
                let answer = self.response(fetch);
                actions.extend(self.core.handle(answer, now));
            }
            at += 1;
        }
        actions
    }

    // The line in the game, and the Gardens that the bridge asked Hypixel for.
    fn asks(&mut self, command: &str, seconds: u64) -> (String, Vec<Fetch>) {
        let now = self.at(seconds);
        self.asked += 1;
        let actions = self.run(prefix_from(6 + self.asked, command), now);
        let gardens = (sent(&actions).into_iter())
            .map(|(fetch, _)| fetch)
            .filter(|fetch| matches!(fetch, Fetch::Garden(_)))
            .collect();
        let shown = answers(&mut self.core, actions, now);
        let [Action::SendInGame(line)] = shown.as_slice() else {
            panic!("{command}: {shown:?}");
        };
        (line.strip_prefix("gc ").unwrap().into(), gardens)
    }

    fn line(&mut self, command: &str) -> String {
        self.asks(command, 0).0
    }
}

#[test]
fn an_answer_shows_in_the_game_and_in_the_bridge_channel() {
    let bold = "**PolarBlunk** (Apple) Garden level **12**, **1,480** visitors served, **84** unique visitors";
    let none = "PolarBlunk (Apple) has no Garden.";
    for (label, apple, line, post) in [
        ("a Garden", (200, garden(30_120, 1_480, 84)), APPLE, bold),
        ("no Garden", (404, NO_GARDEN.into()), none, none),
        (
            "a failed read",
            (502, String::new()),
            UNAVAILABLE,
            UNAVAILABLE,
        ),
    ] {
        for question in from_both("!garden PolarBlunk") {
            let mut world = World::new();
            world.apple = apple.clone();
            let now = world.start;
            let actions = world.run(question, now);
            let shown = told(shown_over_time(&mut world.core, actions, now));
            assert_eq!(shown, (format!("gc {line}"), post.into()), "{label}");
        }
    }
}

#[test]
fn a_named_profile_shows_its_own_garden() {
    let pear = "PolarBlunk (Pear) Garden level 2, 1 visitor served, 1 unique visitor";
    let mut world = World::new();
    assert_eq!(
        world.asks("!garden PolarBlunk pear", 0),
        (pear.into(), vec![garden_of(PEAR_ID)])
    );
    // The profile is kept, and the Garden of the selected one is not read yet.
    assert_eq!(
        world.asks("!garden PolarBlunk", 0),
        (APPLE.into(), vec![garden_of(APPLE_ID)])
    );
    assert_eq!(
        world.line("!garden PolarBlunk lime"),
        "PolarBlunk has no profile Lime, only Apple and Pear."
    );
}

// The totals are those of the wiki page The Garden/Leveling Rewards.
#[test]
fn the_level_follows_the_table_and_goes_on_above_15() {
    for (experience, level) in [
        (0, "1"),
        (69, "1"),
        (70, "2"),
        (139, "2"),
        (140, "3"),
        (280, "4"),
        (520, "5"),
        (1_120, "6"),
        (2_620, "7"),
        (4_620, "8"),
        (7_120, "9"),
        (10_119, "9"),
        (10_120, "10"),
        (20_120, "11"),
        (30_120, "12"),
        (40_120, "13"),
        (50_120, "14"),
        (60_119, "14"),
        (60_120, "15"),
        (70_119, "15"),
        (70_120, "15 (16 with overflow)"),
        (1_060_120, "15 (115 with overflow)"),
        (12_345_678, "15 (1,243 with overflow)"),
    ] {
        let mut world = World::new();
        world.apple.1 = garden(experience, 1_480, 84);
        let expected = APPLE.replace("level 12,", &format!("level {level},"));
        assert_eq!(world.line("!garden PolarBlunk"), expected, "{experience}");
    }
}

#[test]
fn a_crop_shows_its_harvest_and_its_upgrade() {
    let mut world = World::new();
    world.apple.1 = json!({"success": true, "garden": {
        "resources_collected": {"WHEAT": 12_400_000, "INK_SACK:3": 950, "DOUBLE_PLANT": 1_000},
        "crop_upgrade_levels": {"WHEAT": 7, "DOUBLE_PLANT": 0},
    }})
    .to_string();
    let wheat = "harvested 12.4M Wheat in the Garden, crop upgrade 7.";
    let level = "Garden level 1, 0 visitors served, 0 unique visitors";
    let cases = [
        ("wheat", wheat),
        ("WHEAT apple", wheat),
        ("apple wheat x7f ....", wheat),
        ("cocoa beans", "harvested 950 Cocoa Beans in the Garden."),
        ("sunflowers", "harvested 1K Sunflower in the Garden."),
        ("sugar cane", "has harvested no Sugar Cane in the Garden."),
        ("wart", "has harvested no Nether Wart in the Garden."),
        ("x7f", level),
        ("....", level),
    ];
    for (seconds, (typed, expected)) in (0..).step_by(10).zip(cases) {
        assert_eq!(
            world
                .asks(&format!("!garden PolarBlunk {typed}"), seconds)
                .0,
            format!("PolarBlunk (Apple) {expected}"),
            "{typed}"
        );
    }
}

#[test]
fn the_bridge_channel_shows_the_harvest_of_a_crop_in_bold() {
    let mut world = World::new();
    world.apple.1 = json!({"success": true, "garden": {
        "resources_collected": {"WHEAT": 12_400_000}, "crop_upgrade_levels": {"WHEAT": 7},
    }})
    .to_string();
    let now = world.start;
    let actions = world.run(discord("Alice", "!garden PolarBlunk wheat"), now);
    let (_, post) = told(shown_over_time(&mut world.core, actions, now));
    assert_eq!(
        post,
        "**PolarBlunk** (Apple) harvested **12.4M** Wheat in the Garden, crop upgrade **7**."
    );
}

#[test]
fn a_new_garden_without_visitors_is_level_1() {
    let mut world = World::new();
    world.apple.1 = r#"{"success":true,"garden":{"unlocked_plots_ids":[]}}"#.into();
    assert_eq!(
        world.line("!garden PolarBlunk"),
        "PolarBlunk (Apple) Garden level 1, 0 visitors served, 0 unique visitors"
    );
}

#[test]
fn a_question_without_a_hypixel_key_says_what_is_missing() {
    for question in from_both("!garden Steve") {
        let mut world = World::with(keys(false, false));
        let now = world.start;
        let actions = world.run(question, now);
        assert_eq!(sent(&actions), []);
        assert_eq!(
            answers(&mut world.core, actions, now),
            [gc(
                "Lookups need a Hypixel key. The person who hosts the bridge can set one."
            )]
        );
    }
}

#[test]
fn an_answer_counts_for_an_hour_also_one_of_no_garden() {
    for (label, apple, expected) in [
        ("a Garden", (200, garden(30_120, 1_480, 84)), APPLE),
        (
            "no Garden",
            (404, NO_GARDEN.into()),
            "PolarBlunk (Apple) has no Garden.",
        ),
    ] {
        let mut world = World::new();
        world.apple = apple;
        for (seconds, read) in [(0, true), (HOUR - 1, false), (HOUR, true)] {
            let (line, gardens) = world.asks("!garden PolarBlunk", seconds);
            assert_eq!(line, expected, "{label} {seconds}");
            assert_eq!(!gardens.is_empty(), read, "{label} {seconds}");
        }
    }
}

#[test]
fn a_profile_without_a_garden_is_no_failure_in_the_log() {
    // A refusal of the Guild key logs one, so the check can fail.
    for (label, status, body, logs) in [
        ("no Garden", 404, NO_GARDEN, false),
        (
            "a refusal",
            403,
            r#"{"success":false,"cause":"Closed"}"#,
            true,
        ),
    ] {
        let mut core = asks_with_the_guild_key();
        let answer = answered(garden_of(APPLE_ID), status, body);
        let actions = core.0.handle(answer, core.1);
        let logged = (actions.iter()).any(|action| {
            matches!(
                action,
                Action::LogRefusedFetch { .. } | Action::Alert { .. }
            )
        });
        assert_eq!(logged, logs, "{label}: {actions:?}");
    }
}

// Steve is in the guild, and the request for the Garden of Apple is on its way.
fn asks_with_the_guild_key() -> (Core, Instant) {
    let World {
        mut core, start, ..
    } = World::with(keys(true, true));
    let actions = core.handle(prefix_from(7, "!garden Steve"), start);
    assert_eq!(sent(&actions), [(Fetch::Profiles(STEVE), GUILD)]);
    let mut apple = with_id(selected(profile("Apple", 1)), APPLE_ID);
    apple["members"][STEVE.as_str()] = json!({});
    let actions = core.handle(fetched(Fetch::Profiles(STEVE), &body(&[apple])), start);
    assert_eq!(sent(&actions), [(garden_of(APPLE_ID), GUILD)]);
    (core, start)
}

#[test]
fn a_player_whom_the_guild_key_does_not_read_is_asked_with_the_application_key() {
    let (mut core, now) = asks_with_the_guild_key();
    let mut actions = core.handle(refused(garden_of(APPLE_ID), OUTSIDE), now);
    assert_eq!(sent(&actions), [(garden_of(APPLE_ID), APPLICATION)]);
    let read = fetched(garden_of(APPLE_ID), &garden(30_120, 1_480, 84));
    actions.extend(core.handle(read, now));
    let expected = APPLE.replace("PolarBlunk", "Steve");
    assert_eq!(answers(&mut core, actions, now), [gc(&expected)]);
}

#[test]
fn a_failed_read_counts_for_a_minute() {
    let refusal = format!(r#"{{"success":false,"cause":"{INVALID}"}}"#);
    for (label, apple, text) in [
        ("an outage", (502, String::new()), UNAVAILABLE),
        ("a refused key", (403, refusal), API_KEY_REFUSED),
        (
            "another 404",
            (404, r#"{"success":false,"cause":"Unknown path"}"#.into()),
            UNAVAILABLE,
        ),
        ("a 404 without JSON", (404, "Not Found".into()), UNAVAILABLE),
        (
            "a failure with status 200",
            (200, r#"{"success":false,"garden":{}}"#.into()),
            UNAVAILABLE,
        ),
        (
            "an answer without the Garden",
            (200, r#"{"success":true}"#.into()),
            UNAVAILABLE,
        ),
    ] {
        let mut world = World::new();
        world.apple = apple;
        for (seconds, read) in [(0, true), (59, false)] {
            let (line, gardens) = world.asks("!garden PolarBlunk", seconds);
            assert_eq!(line, text, "{label} {seconds}");
            assert_eq!(!gardens.is_empty(), read, "{label} {seconds}");
        }
        if text == UNAVAILABLE {
            world.apple = (200, garden(30_120, 1_480, 84));
            let (line, gardens) = world.asks("!garden PolarBlunk", 60);
            assert_eq!(line, APPLE, "{label}");
            assert_eq!(gardens, [garden_of(APPLE_ID)], "{label}");
        }
    }
}

#[test]
fn the_members_of_a_co_op_share_one_answer() {
    let steves = APPLE.replace("PolarBlunk", "Steve");
    let mut world = World::new();
    assert_eq!(world.asks("!garden PolarBlunk", 0).1.len(), 1);
    assert_eq!(world.asks("!garden Steve", 1), (steves.clone(), vec![]));

    // Both ask while the request is on its way.
    let mut world = World::new();
    let now = world.start;
    let mut actions = Vec::new();
    for (user, name, uuid) in [(7, "PolarBlunk", POLARBLUNK), (8, "Steve", STEVE)] {
        actions.extend((world.core).handle(prefix_from(user, &format!("!garden {name}")), now));
        let profiles = world.response(&Fetch::Profiles(uuid));
        actions.extend(world.core.handle(profiles, now));
    }
    let gardens = |actions: &[Action]| {
        let garden = |action: &&Action| **action == Action::Fetch(garden_of(APPLE_ID));
        actions.iter().filter(garden).count()
    };
    assert_eq!(gardens(&actions), 1);
    actions.extend(world.core.handle(world.response(&garden_of(APPLE_ID)), now));
    assert_eq!(
        answers(&mut world.core, actions, now),
        [gc(APPLE), gc(&steves)]
    );
}

#[test]
fn members_who_ask_about_two_profiles_of_one_player_get_the_garden_of_their_own() {
    let mut world = World::new();
    let now = world.start;
    let mut actions = Vec::new();
    for (user, command) in [(7, "!garden PolarBlunk"), (8, "!garden PolarBlunk pear")] {
        actions.extend(world.core.handle(prefix_from(user, command), now));
    }
    let profiles = world.response(&Fetch::Profiles(POLARBLUNK));
    actions.extend(world.core.handle(profiles, now));
    for garden in [PEAR_ID, APPLE_ID] {
        let garden = world.response(&garden_of(garden));
        actions.extend(world.core.handle(garden, now));
    }
    let pear = "PolarBlunk (Pear) Garden level 2, 1 visitor served, 1 unique visitor";
    assert_eq!(
        answers(&mut world.core, actions, now),
        [gc(pear), gc(APPLE)]
    );
}

#[test]
fn both_requests_name_the_command() {
    let mut world = World::new();
    let now = world.start;
    let actions = world.run(prefix_from(9, "!garden PolarBlunk"), now);
    assert_eq!(
        lines(&actions),
        [
            ("profiles", APPLICATION, "garden", member(9)),
            ("garden", APPLICATION, "garden", member(9)),
        ]
    );
}

#[test]
fn a_profile_without_an_id_has_no_garden_to_read() {
    let mut world = World::new();
    let now = world.start;
    let mut actions = world.core.handle(prefix_from(7, "!garden PolarBlunk"), now);
    let without = body(&[selected(profile("Apple", 1))]);
    actions.extend((world.core).handle(fetched(Fetch::Profiles(POLARBLUNK), &without), now));
    assert_eq!(answers(&mut world.core, actions, now), [gc(UNAVAILABLE)]);
}

#[test]
fn an_old_answer_shows_the_time_of_its_older_part() {
    let old = "\n-# Updated <t:1700000003:R>.";
    let mut world = World::new();
    world.asks("!garden PolarBlunk", 0);
    for (command, second) in [
        ("!garden PolarBlunk", 300),
        ("!garden PolarBlunk pear", 301),
    ] {
        let now = world.at(second);
        let actions = world.run(prefix_from(second, command), now);
        let (_, post) = told(shown_over_time(&mut world.core, actions, now));
        assert!(post.ends_with(old), "{command}: {post}");
    }
}
