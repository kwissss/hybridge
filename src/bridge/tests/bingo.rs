// !bingo, whose answer needs what the player did in the Bingo events, and then the latest event.
// The answers of Hypixel are written by hand.
use serde_json::{Value, json};

use super::guild_key_refusals::{INVALID, OUTSIDE, refused};
use super::guild_keys::{APPLICATION, GUILD, keys, sent, steve_in_the_guild};
use super::live_answers::{from_both, told};
use super::lookups::{answered, answers, prefix_from};
use super::members_page::fetches;
use super::next_mayor::core_at;
use super::rejected_keys::API_KEY_REFUSED;
use super::request_causes::{lines, member};
use super::*;

const STEVES: Fetch = Fetch::Bingo(STEVE);
const EVENT: u64 = 60;
const NEVER_PLAYED: &str = r#"{"success":false,"cause":"No bingo data could be found"}"#;
const HAS_NOT_PLAYED: &str = "Steve has not played Bingo.";
const UNAVAILABLE: &str = "The Hypixel API is not available. Try again later.";
const HOUR: u64 = 3600;
const START: u64 = 1_700_000_000;
const END: u64 = 1_700_600_000;

// Of each event, its number, the points, and how many goals the player completed.
pub(super) fn bingo(events: &[(u64, u64, usize)]) -> String {
    let events: Vec<Value> = (events.iter())
        .map(|(key, points, goals)| {
            let goals = vec!["example_goal"; *goals];
            json!({"key": key, "points": points, "completed_goals": goals})
        })
        .collect();
    json!({"success": true, "events": events}).to_string()
}

// The event EVENT, with 20 goals of a player and 2 of the whole community.
pub(super) fn event() -> String {
    let goal = json!({"id": "example_goal", "name": "Example"});
    let community = json!({
        "id": "example_community_goal", "name": "Example", "tiers": [100, 200], "progress": 150,
    });
    let goals = [vec![goal; 20], vec![community; 2]].concat();
    json!({
        "success": true, "id": EVENT, "start": START * 1000, "end": END * 1000, "goals": goals,
    })
    .to_string()
}

// 310 points from 14 events, with this number and these goals in the last one.
pub(super) fn played(last: u64, goals: usize) -> String {
    let before = (1..=13).map(|key| (key, 20, 9));
    let events: Vec<_> = before.chain([(last, 50, goals)]).collect();
    bingo(&events)
}

// The status and the body of the answer about the player, and the body of the one about the event.
type Answers<'a> = ((u16, &'a str), &'a str);

// The actions after the question, and after the answer to each request that follows.
fn run(core: &mut Core, asks: Event, now: Instant, (player, event): Answers) -> Vec<Action> {
    let mut actions = core.handle(asks, now);
    let mut at = 0;
    while at < actions.len() {
        let answer = match &actions[at] {
            Action::Fetch(STEVES) => Some(answered(STEVES, player.0, player.1)),
            Action::Fetch(Fetch::BingoEvent) => Some(fetched(Fetch::BingoEvent, event)),
            _ => None,
        };
        actions.extend(answer.into_iter().flat_map(|it| core.handle(it, now)));
        at += 1;
    }
    actions
}

// The line in the game and the text in the bridge channel.
fn shown(asks: Event, time: u64, answers: Answers) -> (String, String) {
    let (mut core, now) = core_at(settings(), time);
    let actions = run(&mut core, asks, now, answers);
    let (line, post) = told(shown_over_time(&mut core, actions, now));
    (line.strip_prefix("gc ").expect(&line).into(), post)
}

#[test]
fn an_answer_shows_the_points_and_the_goals_of_the_event_in_the_game_and_in_the_bridge_channel() {
    let points = "Steve has 310 Bingo points from 14 events";
    let bold = "**Steve** has **310** Bingo points from 14 events";
    let event = event();
    let run = [START, END - 1];
    let over = [END, END + 30 * 86_400];
    let not_started = [START - 86_400, START - 1];
    let current = (
        ", and 17 of 20 goals in the current one.",
        ", and **17** of 20 goals in the current one.",
    );
    let none_yet = ", and no goals in the current one yet.";
    let last = (
        ", and 17 of 20 goals in the last one.",
        ", and **17** of 20 goals in the last one.",
    );
    let zero = (
        ", and 0 of 20 goals in the last one.",
        ", and **0** of 20 goals in the last one.",
    );
    for (label, times, player, event, (ending, bold_ending)) in [
        ("it runs", run, played(EVENT, 17), &*event, current),
        (
            "no goal yet",
            run,
            played(EVENT, 0),
            &event,
            (none_yet, none_yet),
        ),
        (
            "no entry yet",
            run,
            played(14, 17),
            &event,
            (none_yet, none_yet),
        ),
        ("it is over", over, played(EVENT, 17), &event, last),
        ("over without a goal", over, played(EVENT, 0), &event, zero),
        (
            "over without an entry",
            over,
            played(14, 17),
            &event,
            (".", "."),
        ),
        (
            "not started",
            not_started,
            played(14, 17),
            &event,
            (".", "."),
        ),
        (
            "no data",
            run,
            played(EVENT, 17),
            r#"{"success":false}"#,
            (".", "."),
        ),
    ] {
        for time in times {
            for asks in from_both("!bingo Steve") {
                let shown = shown(asks, time, ((200, &player), event));
                let expected = (format!("{points}{ending}"), format!("{bold}{bold_ending}"));
                assert_eq!(shown, expected, "{label} at {time}");
            }
        }
    }
}

#[test]
fn one_point_from_one_event_and_a_player_who_never_played_have_words_of_their_own() {
    let event = event();
    for (label, status, body, line, post) in [
        (
            "one point",
            200,
            bingo(&[(EVENT, 1, 1)]),
            "Steve has 1 Bingo point from 1 event, and 1 of 20 goals in the last one.",
            "**Steve** has **1** Bingo point from 1 event, and **1** of 20 goals in the last one.",
        ),
        (
            "thousands",
            200,
            bingo(&[(1, 1_000, 20), (2, 234, 20)]),
            "Steve has 1,234 Bingo points from 2 events.",
            "**Steve** has **1,234** Bingo points from 2 events.",
        ),
        (
            "never played",
            404,
            NEVER_PLAYED.into(),
            HAS_NOT_PLAYED,
            HAS_NOT_PLAYED,
        ),
        ("no entry", 200, bingo(&[]), HAS_NOT_PLAYED, HAS_NOT_PLAYED),
    ] {
        for asks in from_both("!bingo Steve") {
            let shown = shown(asks, END, ((status, &body), &event));
            assert_eq!(shown, (line.into(), post.into()), "{label}");
        }
    }
}

// What one member after the other gets, each with a cooldown of their own.
struct World {
    core: Core,
    start: Instant,
    asked: u64,
}

impl World {
    fn new() -> Self {
        let (core, start) = core_at(settings(), START);
        let asked = 6;
        Self { core, start, asked }
    }

    // The line in the game, and the requests to Hypixel.
    fn asks(&mut self, seconds: u64, answers_of_hypixel: Answers) -> (String, Vec<Fetch>) {
        let now = self.start + Duration::from_secs(seconds);
        self.asked += 1;
        let asks = prefix_from(self.asked, "!bingo Steve");
        let actions = run(&mut self.core, asks, now, answers_of_hypixel);
        let requests = fetches(&actions).into_iter().cloned().collect();
        let shown = answers(&mut self.core, actions, now);
        let [Action::SendInGame(line)] = shown.as_slice() else {
            panic!("{shown:?}");
        };
        (line.strip_prefix("gc ").unwrap().into(), requests)
    }
}

const POINTS: &str = "Steve has 310 Bingo points from 14 events.";
const WITH_GOALS: &str =
    "Steve has 310 Bingo points from 14 events, and 17 of 20 goals in the current one.";

#[test]
fn an_answer_and_the_event_count_for_an_hour_also_the_answer_of_a_player_who_never_played() {
    let (player, event) = (played(EVENT, 17), event());
    for (label, player, line, requests) in [
        (
            "played",
            (200, player.as_str()),
            WITH_GOALS,
            &[STEVES, Fetch::BingoEvent][..],
        ),
        (
            "never played",
            (404, NEVER_PLAYED),
            HAS_NOT_PLAYED,
            &[STEVES],
        ),
    ] {
        let mut world = World::new();
        for (second, requests) in [(0, requests), (HOUR - 1, &[]), (HOUR, requests)] {
            let shown = world.asks(second, (player, &event));
            assert_eq!(shown, (line.into(), requests.into()), "{label} {second}");
        }
    }
}

#[test]
fn a_failed_read_of_the_player_counts_for_a_minute() {
    let refusal = format!(r#"{{"success":false,"cause":"{INVALID}"}}"#);
    let (player, event) = (played(EVENT, 17), event());
    for (label, status, body, text) in [
        ("an outage", 502, "", UNAVAILABLE),
        ("a refused key", 403, &*refusal, API_KEY_REFUSED),
        (
            "another 404",
            404,
            r#"{"success":false,"cause":"Unknown path"}"#,
            UNAVAILABLE,
        ),
        ("a 404 without JSON", 404, "Not Found", UNAVAILABLE),
        (
            "a failure with status 200",
            200,
            r#"{"success":false,"events":[]}"#,
            UNAVAILABLE,
        ),
        ("no list of events", 200, r#"{"success":true}"#, UNAVAILABLE),
        (
            "an entry without points",
            200,
            r#"{"success":true,"events":[{"key":1,"completed_goals":[]}]}"#,
            UNAVAILABLE,
        ),
        (
            "points that are no number",
            200,
            r#"{"success":true,"events":[{"key":1,"points":"5","completed_goals":[]}]}"#,
            UNAVAILABLE,
        ),
        (
            "an entry without its event",
            200,
            r#"{"success":true,"events":[{"points":5,"completed_goals":[]}]}"#,
            UNAVAILABLE,
        ),
        (
            "an entry without goals",
            200,
            r#"{"success":true,"events":[{"key":1,"points":5}]}"#,
            UNAVAILABLE,
        ),
    ] {
        let mut world = World::new();
        for (second, requests) in [(0, &[STEVES][..]), (59, &[])] {
            let shown = world.asks(second, ((status, body), &event));
            assert_eq!(shown, (text.into(), requests.into()), "{label} {second}");
        }
        if text == UNAVAILABLE {
            let shown = world.asks(60, ((200, &player), &event));
            let requests = vec![STEVES, Fetch::BingoEvent];
            assert_eq!(shown, (WITH_GOALS.into(), requests), "{label}");
        }
    }
}

#[test]
fn a_failed_read_of_the_event_counts_for_a_minute() {
    let (player, good) = (played(EVENT, 17), event());
    let player = (200, player.as_str());
    let without = |key: &str| {
        let mut event: Value = serde_json::from_str(&good).unwrap();
        event.as_object_mut().unwrap().remove(key);
        event.to_string()
    };
    for bad in ["Bad Gateway".into()]
        .into_iter()
        .chain(["id", "start", "end", "goals"].map(without))
    {
        let mut world = World::new();
        for (second, requests) in [(0, &[STEVES, Fetch::BingoEvent][..]), (59, &[])] {
            let shown = world.asks(second, (player, &bad));
            assert_eq!(shown, (POINTS.into(), requests.into()), "{bad} {second}");
        }
        let shown = world.asks(60, (player, &good));
        assert_eq!(shown, (WITH_GOALS.into(), vec![Fetch::BingoEvent]), "{bad}");
        // The event of the last good read is too old by now.
        let shown = world.asks(60 + HOUR, (player, &bad));
        let requests = vec![STEVES, Fetch::BingoEvent];
        assert_eq!(shown, (POINTS.into(), requests), "{bad} an hour later");
    }
}

#[test]
fn a_question_without_a_hypixel_key_says_what_is_missing() {
    for asks in from_both("!bingo Steve") {
        let (mut core, now) = settled_core_with((keys(false, false), knows_steve()));
        let actions = core.handle(asks, now);
        assert_eq!(sent(&actions), []);
        assert_eq!(
            answers(&mut core, actions, now),
            [gc(
                "Lookups need a Hypixel key. The person who hosts the bridge can set one."
            )]
        );
    }
}

// Steve is in the guild, so the Guild key reads him first.
#[test]
fn a_player_who_never_played_is_no_failure_in_the_log() {
    // A refusal logs one, so the check can fail.
    let closed = r#"{"success":false,"cause":"Closed"}"#;
    for (status, body, logs) in [(404, NEVER_PLAYED, false), (403, closed, true)] {
        let (mut core, now) = steve_in_the_guild(keys(true, true));
        let actions = core.handle(prefix_from(7, "!bingo Steve"), now);
        assert_eq!(sent(&actions), [(STEVES, GUILD)]);
        let actions = core.handle(answered(STEVES, status, body), now);
        let logged = (actions.iter()).any(|action| {
            matches!(
                action,
                Action::LogRefusedFetch { .. } | Action::Alert { .. }
            )
        });
        assert_eq!(logged, logs, "{body}: {actions:?}");
    }
}

#[test]
fn a_player_whom_the_guild_key_does_not_read_is_asked_with_the_application_key() {
    let (mut core, now) = steve_in_the_guild(keys(true, true));
    let outside = core.handle(prefix_from(8, "!bingo PolarBlunk"), now);
    assert_eq!(sent(&outside), [(Fetch::Bingo(POLARBLUNK), APPLICATION)]);
    let mut actions = core.handle(prefix_from(7, "!bingo Steve"), now);
    actions.extend(core.handle(refused(STEVES, OUTSIDE), now));
    assert_eq!(sent(&actions), [(STEVES, GUILD), (STEVES, APPLICATION)]);
    // Only a request with a key logs who asked.
    let by = member(7);
    let expected = [
        ("bingo", GUILD, "bingo", by.clone()),
        ("bingo", APPLICATION, "bingo", by),
    ];
    actions.extend(core.handle(fetched(STEVES, &played(EVENT, 17)), now));
    assert_eq!(fetches(&actions).last(), Some(&&Fetch::BingoEvent));
    assert_eq!(lines(&actions), expected);
    actions.extend(core.handle(fetched(Fetch::BingoEvent, "{}"), now));
    assert_eq!(answers(&mut core, actions, now), [gc(POINTS)]);
}

#[test]
fn members_who_ask_during_the_reads_share_them() {
    let (mut core, now) = core_at(settings(), START);
    let mut actions = Vec::new();
    for event in [
        prefix_from(7, "!bingo Steve"),
        prefix_from(8, "!bingo Steve"),
        fetched(STEVES, &played(EVENT, 17)),
        prefix_from(9, "!bingo Steve"),
        fetched(Fetch::BingoEvent, &event()),
    ] {
        actions.extend(core.handle(event, now));
    }
    assert_eq!(fetches(&actions), [&STEVES, &Fetch::BingoEvent]);
    let shown = answers(&mut core, actions, now);
    assert_eq!(shown, [WITH_GOALS; 3].map(gc));
}
