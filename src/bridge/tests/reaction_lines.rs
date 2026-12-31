// The lines about reactions in the send queue, and what the bridge records of them.
use super::mute_sync::mute;
use super::reaction_bridge::{Bridge, POST, WAIT, outcomes, reaction, results, seen, steve_known};
use super::*;

const LINE: &str = "Loaf [to] Steve: reacted :fire:";
// The line has 31 characters, and 0.18 of 31 rounds up to 6, so the ending has 7 dots.
const AGAIN: &str = "Loaf [to] Steve: reacted :fire: .......";

fn outcome(lost: Option<LostReason>, second_try: bool, since_first: u64) -> ReactionLineOutcome {
    ReactionLineOutcome {
        message: super::player_links::id(POST),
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
            vec![(3999, Event::Tick, vec![]), (4000, Event::Tick, vec![])],
            outcome(Some(LostReason::NoAnswer), false, 7000),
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
        message: super::player_links::id(901),
        ..first
    };
    assert_eq!(outcomes(&stopped), [first, second]);
    assert_eq!(outcomes(&bridge.handle(WAIT + 10, echo(LINE))), []);
}

// Each case has the steps before and after the press on a switch, and the reaction lines that go
// out after the press while `relay.reactions` stays on.
#[test]
fn a_line_that_the_queue_still_has_ends_without_a_trace_when_the_switch_goes_off() {
    type Steps = fn() -> Vec<(u64, Event)>;
    let cases: [(&str, Steps, Steps, &[&str]); 8] = [
        (
            "no connection",
            || {
                vec![
                    (0, Event::Disconnected(Side::Minecraft)),
                    (WAIT, Event::Tick),
                ]
            },
            || vec![(WAIT + 300, Event::Connected(Side::Minecraft))],
            &[LINE],
        ),
        (
            "another chat line on its way",
            || vec![(WAIT - 100, discord("Alice", "one")), (WAIT, Event::Tick)],
            || vec![(WAIT + 300, echo("Alice: one"))],
            &[LINE],
        ),
        (
            "a second try after a repeat",
            || vec![(WAIT, Event::Tick), (WAIT + 10, line(REPEAT))],
            Vec::new,
            &[AGAIN],
        ),
        (
            "a second try after a refusal for speed",
            || vec![(WAIT, Event::Tick), (WAIT + 10, line(SPAM))],
            Vec::new,
            &[LINE],
        ),
        (
            "on its way, and then a repeat",
            || vec![(WAIT, Event::Tick)],
            || vec![(WAIT + 300, line(REPEAT))],
            &[AGAIN],
        ),
        (
            "on its way, and then refused for speed",
            || vec![(WAIT, Event::Tick)],
            || vec![(WAIT + 300, line(SPAM))],
            &[LINE],
        ),
        (
            "on its way, and then shown",
            || vec![(WAIT, Event::Tick)],
            || vec![(WAIT + 300, echo(LINE))],
            &[],
        ),
        (
            "on its way without an answer",
            || vec![(WAIT, Event::Tick)],
            Vec::new,
            &[],
        ),
    ];
    for (case, before, after, lines) in cases {
        for toggles in [
            &["commands.fun"][..],
            &["relay.reactions"],
            &["relay.reactions", "relay.reactions"],
        ] {
            let case = format!("{case}, {toggles:?}");
            let mut bridge = Bridge::with_line();
            bridge.fire(0, 7);
            for (ms, event) in before() {
                bridge.handle(ms, event);
            }
            let mut all = Vec::new();
            for (ms, toggle) in (WAIT + 100..).step_by(100).zip(toggles) {
                all.extend(bridge.admin(ms, &format!("toggle:{toggle}"), &[]));
            }
            for (ms, event) in after() {
                let actions = bridge.handle(ms, event);
                all.extend(bridge.shown_back(ms, actions));
            }
            for ms in (WAIT + 400..=20_000).step_by(100) {
                let actions = bridge.handle(ms, Event::Tick);
                all.extend(bridge.shown_back(ms, actions));
            }
            let on = toggles == ["commands.fun"];
            assert_eq!(outcomes(&all).len(), usize::from(on), "{case}");
            let reacted = sends(all).into_iter().filter(
                |action| matches!(action, Action::SendInGame(text) if text.contains(": reacted ")),
            );
            let expected: Vec<Action> = lines.iter().filter(|_| on).map(|text| gc(text)).collect();
            assert_eq!(reacted.collect::<Vec<_>>(), expected, "{case}");
        }
    }
}

// The wait has ended, and no tick came before the press.
#[test]
fn the_press_that_turns_the_switch_off_sends_no_reaction_line() {
    for (switch, expected) in [
        ("commands.fun", vec![gc(LINE)]),
        ("relay.reactions", vec![]),
    ] {
        let mut bridge = Bridge::with_line();
        bridge.fire(0, 7);
        let at = bridge.at(1000);
        super::panel::open(&mut bridge.core, at);
        let press = super::panel::panel_press(&format!("toggle:{switch}"), &[], "b1");
        assert_eq!(sends(bridge.handle(WAIT, press)), expected, "{switch}");
    }
}

fn recorded(
    result: ReactionResult,
    message_age: u64,
    newer_lines: u64,
    since_first: Option<u64>,
) -> SeenReaction {
    SeenReaction {
        message: super::player_links::id(POST),
        chat: Chat::Guild,
        result,
        message_age: Duration::from_millis(message_age),
        newer_lines,
        since_first: since_first.map(Duration::from_millis),
    }
}

#[test]
fn each_reaction_to_a_line_is_recorded_with_its_timings() {
    let mut bridge = Bridge::new(steve_known());
    // Discord names the post later, and the ages count from the arrival of the line.
    let said = bridge.handle(0, line("Guild > Steve: hi"));
    bridge.handle(200, line("Guild > Steve: more"));
    bridge.named(500, &said, Chat::Guild, POST);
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
            [recorded(result, ms, newer, Some(ms - 1000))],
            "{ms}"
        );
        let after = bridge.handle(ms + 50, Event::Tick);
        bridge.shown_back(ms + 50, after);
    }
}

// Member 8 is linked to Bob, who is banned, and member 9 to Alex, who is muted.
#[test]
fn a_reaction_of_a_banned_or_muted_member_is_recorded_with_its_timings() {
    let mut bridge = Bridge::new(Kept {
        player_names: super::player_links::directory_knows(&["Steve", "Alex", "Bob"]),
        links: vec![
            super::player_links::link(8, "Bob"),
            super::player_links::link(9, "Alex"),
        ],
        bans: vec![Ban {
            uuid: super::player_links::uuid_for("Bob"),
            ..super::bans::ban("griefing", None)
        }],
        mutes: vec![mute(ALEX, 100_000, &[])],
        ..Kept::default()
    });
    bridge.steve_says(0, Chat::Guild, POST);
    let steps = [
        (1000, 8, ReactionResult::Banned, 0, None),
        (1100, 9, ReactionResult::Muted, 0, None),
        (2000, 7, ReactionResult::Started, 0, Some(0)),
        (2100, 8, ReactionResult::Banned, 0, Some(100)),
        (2200, 9, ReactionResult::Muted, 0, Some(200)),
        // Steve's next line came at 2500 ms, and the first line is old at 10 minutes.
        (3000, 8, ReactionResult::Banned, 1, Some(1000)),
        (3100, 9, ReactionResult::Muted, 1, Some(1100)),
        (600_000, 8, ReactionResult::Banned, 1, Some(598_000)),
        (600_100, 9, ReactionResult::Muted, 1, Some(598_100)),
    ];
    for (ms, member, result, newer, since_first) in steps {
        if ms == 3000 {
            bridge.handle(2500, line("Guild > Steve: more"));
        }
        assert_eq!(
            seen(&bridge.fire(ms, member)),
            [recorded(result, ms, newer, since_first)],
            "{ms}"
        );
    }
}

// An old reaction can be the first one, and a reaction without one before it has no time since it.
#[test]
fn the_time_since_the_first_reaction_starts_with_one_that_counts() {
    let mut bridge = Bridge::new(Kept {
        links: vec![super::player_links::link(9, "Alex")],
        mutes: vec![mute(ALEX, 100_000, &[])],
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
