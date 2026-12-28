// The lines about reactions in the send queue, and what the bridge records of them.
use super::reaction_bridge::{Bridge, POST, WAIT, outcomes, reaction, results, seen, steve_known};
use super::*;

const LINE: &str = "Loaf [to] Steve: reacted :fire:";
// The line has 31 characters, and 0.18 of 31 rounds up to 6, so the ending has 7 dots.
const AGAIN: &str = "Loaf [to] Steve: reacted :fire: .......";

fn outcome(lost: Option<LostReason>, second_try: bool, since_first: u64) -> ReactionLineOutcome {
    ReactionLineOutcome {
        message: super::auto_links::id(POST),
        chat: Chat::Guild,
        lost,
        reactions: 1,
        second_try,
        since_first: Duration::from_millis(since_first),
    }
}

#[test]
fn every_other_line_goes_ahead_of_a_waiting_reaction_line() {
    let g = |text: &str| Action::SendInGame(text.into());
    let cases = [
        ("a message", discord("Bob", "two"), vec![gc("Bob: two")]),
        (
            "an answer",
            line("Guild > Steve: !link"),
            vec![gc(
                "Run /link on Discord to get a code, then type !link <code> here.",
            )],
        ),
        (
            "a guild command",
            line("Guild > Steve: !online"),
            vec![g("g online")],
        ),
        (
            "the online line",
            line(ACCOUNT_JOINED),
            vec![g("g members"), online_line()],
        ),
    ];
    for (case, event, ahead) in cases {
        let mut bridge = Bridge::with_line();
        bridge.fire(0, 7);
        // The message is on its way when the wait of the reaction line ends.
        let first = bridge.handle(WAIT - 100, discord("Alice", "one"));
        assert_eq!(sends(first), [gc("Alice: one")], "{case}");
        bridge.handle(WAIT, Event::Tick);
        bridge.handle(WAIT + 100, event);
        bridge.handle(WAIT + 200, echo("Alice: one"));
        let expected: Vec<Action> = ahead.into_iter().chain([gc(LINE)]).collect();
        assert_eq!(bridge.sends(WAIT + 300, 9000), expected, "{case}");
    }
}

#[test]
fn a_second_try_goes_ahead_of_the_other_lines_but_not_of_the_online_line() {
    let mut bridge = Bridge::with_line();
    bridge.fire(0, 7);
    assert_eq!(sends(bridge.handle(WAIT, Event::Tick)), [gc(LINE)]);
    bridge.handle(WAIT + 10, discord("Alice", "one"));
    bridge.handle(WAIT + 20, line(REPEAT));
    bridge.handle(WAIT + 30, line(ACCOUNT_JOINED));
    assert_eq!(
        bridge.sends(WAIT + 500, 9000),
        [
            Action::SendInGame("g members".into()),
            online_line(),
            gc(AGAIN),
            gc("Alice: one"),
        ]
    );
}

// Each step of Hypixel's answers to the line: the answer, and what goes out after it.
#[test]
fn a_reaction_line_has_one_outcome_and_a_lost_one_gets_no_mark() {
    type Steps = Vec<(u64, Event, Vec<Action>)>;
    let shown = || echo(LINE);
    let cases: [(&str, Steps, ReactionLineOutcome); 7] = [
        (
            "shown",
            vec![(100, shown(), vec![])],
            outcome(None, false, 3100),
        ),
        (
            "shown on the second try after a repeat",
            vec![
                (100, line(REPEAT), vec![]),
                (500, Event::Tick, vec![gc(AGAIN)]),
                (700, echo(AGAIN), vec![]),
            ],
            outcome(None, true, 3700),
        ),
        (
            "a repeat twice",
            vec![
                (100, line(REPEAT), vec![]),
                (500, Event::Tick, vec![gc(AGAIN)]),
                (600, line(REPEAT), vec![]),
            ],
            outcome(Some(LostReason::Repeat), true, 3600),
        ),
        (
            "too fast twice",
            vec![
                (100, line(SPAM), vec![]),
                (500, Event::Tick, vec![gc(LINE)]),
                (600, line(SPAM), vec![]),
            ],
            outcome(Some(LostReason::TooFast), true, 3600),
        ),
        (
            "refused",
            vec![(100, line(REJECTIONS[1]), vec![])],
            outcome(Some(LostReason::Refused), false, 3100),
        ),
        (
            "no answer",
            vec![(2999, Event::Tick, vec![]), (3000, Event::Tick, vec![])],
            outcome(Some(LostReason::NoAnswer), false, 6000),
        ),
        (
            "disconnected",
            vec![(100, Event::Disconnected(Side::Minecraft), vec![])],
            outcome(Some(LostReason::Disconnected), false, 3100),
        ),
    ];
    for (case, steps, expected) in cases {
        let mut bridge = Bridge::with_line();
        bridge.fire(0, 7);
        assert_eq!(
            sends(bridge.handle(WAIT, Event::Tick)),
            [gc(LINE)],
            "{case}"
        );
        let mut all = Vec::new();
        for (ms, event, sent) in steps {
            let actions = bridge.handle(WAIT + ms, event);
            assert_eq!(sends_of(&actions), sent, "{case}, {ms} ms");
            all.extend(actions);
        }
        for ms in (WAIT + 3100..=20_000).step_by(100) {
            all.extend(bridge.handle(ms, Event::Tick));
        }
        assert_eq!(outcomes(&all), [expected], "{case}");
        assert_eq!(marks(&all), 0, "{case}: {all:?}");
    }
}

fn sends_of(actions: &[Action]) -> Vec<Action> {
    let sends = actions.iter().filter_map(|action| match action {
        Action::SendInGame(text) => Some(Action::SendInGame(text.clone())),
        _ => None,
    });
    sends.collect()
}

fn marks(actions: &[Action]) -> usize {
    let mark = |action: &&Action| {
        matches!(
            action,
            Action::AddReaction { .. }
                | Action::Reply { .. }
                | Action::MessageLost(_)
                | Action::Alert {
                    kind: AlertKind::Problem,
                    ..
                }
        )
    };
    actions.iter().filter(mark).count()
}

// The 15 seconds count from the end of the wait.
#[test]
fn without_a_connection_a_reaction_line_waits_15_seconds_and_is_then_lost() {
    let mut bridge = Bridge::with_line();
    bridge.handle(0, Event::Disconnected(Side::Minecraft));
    bridge.fire(0, 7);
    bridge.handle(WAIT, Event::Tick);
    assert_eq!(outcomes(&bridge.handle(WAIT + 14_999, Event::Tick)), []);
    assert_eq!(
        without_alerts(bridge.handle(WAIT + 15_000, Event::Tick)),
        [Action::ReactionLineDone(outcome(
            Some(LostReason::TooOld),
            false,
            18_000
        ))]
    );
}

#[test]
fn a_stop_ends_each_reaction_line_in_the_queue_and_on_its_way() {
    let mut bridge = Bridge::with_line();
    bridge.steve_says(0, Chat::Guild, 901);
    bridge.fire(0, 7);
    bridge.reacts(0, reaction(8, "🔥", 901));
    assert_eq!(sends(bridge.handle(WAIT, Event::Tick)), [gc(LINE)]);
    let stopped = bridge.handle(WAIT, Event::ShuttingDown(StopReason::Sigterm));
    let first = outcome(Some(LostReason::Stopping), false, WAIT);
    let second = ReactionLineOutcome {
        message: super::auto_links::id(901),
        ..first
    };
    assert_eq!(outcomes(&stopped), [first, second]);
    assert_eq!(outcomes(&bridge.handle(WAIT + 10, echo(LINE))), []);
}

#[test]
fn each_reaction_to_a_line_is_recorded_with_its_timings() {
    let mut bridge = Bridge::new(steve_known());
    // Discord names the post later, and the ages count from the arrival of the line.
    let said = bridge.handle(0, line("Guild > Steve: hi"));
    bridge.handle(200, line("Guild > Steve: more"));
    bridge.named(500, &said, Chat::Guild, POST);
    let expected = |result, message_age, newer_lines, since_first| SeenReaction {
        message: super::auto_links::id(POST),
        chat: Chat::Guild,
        result,
        message_age: Duration::from_millis(message_age),
        newer_lines,
        since_first: Some(Duration::from_millis(since_first)),
    };
    let steps = [
        (1000, 1, ReactionResult::Started, 1),
        (1500, 2, ReactionResult::Joined, 1),
        (1600, 2, ReactionResult::Repeated, 1),
        (5000, 3, ReactionResult::Started, 1),
        (9000, 4, ReactionResult::Started, 1),
        (13_000, 5, ReactionResult::Capped, 1),
        (13_100, 5, ReactionResult::Repeated, 1),
        (600_000, 6, ReactionResult::Old, 1),
        (600_100, 6, ReactionResult::Repeated, 1),
    ];
    for (ms, member, result, newer) in steps {
        assert_eq!(
            seen(&bridge.fire(ms, member)),
            [expected(result, ms, newer, ms - 1000)],
            "{ms}"
        );
        let after = bridge.handle(ms + 50, Event::Tick);
        bridge.shown_back(ms + 50, after);
    }
}

// An old reaction can be the first one, and a reaction without one before it has no time since it.
#[test]
fn the_time_since_the_first_reaction_starts_with_one_that_counts() {
    let mut bridge = Bridge::new(Kept {
        links: vec![super::auto_links::link(9, "Alex")],
        mutes: vec![(ALEX, Duration::from_secs(100_000))],
        ..steve_known()
    });
    bridge.steve_says(0, Chat::Guild, POST);
    let since = |actions: Vec<Action>| seen(&actions)[0].since_first;
    assert_eq!(since(bridge.fire(100, 9)), None);
    let old = bridge.fire(600_000, 7);
    assert_eq!(results(&old), [ReactionResult::Old]);
    assert_eq!(since(old), Some(Duration::ZERO));
    assert_eq!(
        since(bridge.fire(600_100, 9)),
        Some(Duration::from_millis(100))
    );
}
