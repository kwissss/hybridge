use super::lost_replies::{REPEATED, lost_reply};
use super::reaction_bridge::{Bridge, WAIT};
use super::*;

#[test]
fn a_late_rejection_drops_only_the_message_that_caused_it() {
    let (mut core, now) = settled_core();
    let at = |ms| now + Duration::from_millis(ms);
    let one = NonZeroU64::new(1).unwrap();
    let a = "a".repeat(240);
    let b = "b".repeat(20);
    let steps = [
        (
            discord_with_id(1, &format!("{a} {b}")),
            0,
            vec![gc(&format!("Alice: {a} ➩"))],
        ),
        (discord_with_id(2, "two"), 10, vec![]),
        (Event::Tick, 1000, vec![]),
        (Event::Tick, 1500, vec![]),
        (
            line(REPEAT),
            1600,
            vec![
                rejected(one),
                lost(one, LostReason::Repeat),
                lost_reply(1, REPEATED),
                gc("Alice: two"),
            ],
        ),
        (
            echo("Alice: two"),
            2000,
            vec![Action::RelayedToGame(Chat::Guild)],
        ),
        (Event::Tick, 6000, vec![]),
    ];
    for (step, (event, ms, expected)) in steps.into_iter().enumerate() {
        assert_eq!(
            without_saves(without_alerts(core.handle(event, at(ms)))),
            expected,
            "step {step}"
        );
    }
}

#[test]
fn a_line_without_an_answer_fails_after_the_wait() {
    let (mut core, now) = settled_core();
    let at = |ms| now + Duration::from_millis(ms);
    let one = NonZeroU64::new(1).unwrap();
    let steps = [
        (discord_with_id(1, "one"), 0, vec![gc("Alice: one")]),
        (discord_with_id(2, "two"), 10, vec![]),
        (Event::Tick, 1000, vec![]),
        (Event::Tick, 3999, vec![]),
        (
            Event::Tick,
            4000,
            vec![
                rejected(one),
                lost(one, LostReason::NoAnswer),
                gc("Alice: two"),
            ],
        ),
        // An answer after the wait is the next line's.
        (
            echo("Alice: two"),
            4100,
            vec![Action::RelayedToGame(Chat::Guild)],
        ),
    ];
    for (step, (event, ms, expected)) in steps.into_iter().enumerate() {
        assert_eq!(
            without_saves(without_alerts(core.handle(event, at(ms)))),
            expected,
            "step {step}"
        );
    }
}

#[test]
fn a_line_that_the_game_shows_just_before_the_wait_ends_counts_as_relayed() {
    let (mut core, now) = settled_core();
    let at = |ms| now + Duration::from_millis(ms);
    let steps = [
        (discord_with_id(1, "one"), 0, vec![gc("Alice: one")]),
        (Event::Tick, 3700, vec![]),
        (
            echo("Alice: one"),
            3800,
            vec![Action::RelayedToGame(Chat::Guild)],
        ),
        (Event::Tick, 9000, vec![]),
    ];
    for (step, (event, ms, expected)) in steps.into_iter().enumerate() {
        assert_eq!(
            without_saves(without_alerts(core.handle(event, at(ms)))),
            expected,
            "step {step}"
        );
    }
}

// The kinds of the bridge's own chat lines that the log names, from a login to 11 seconds after it,
// where Hypixel answers a line with `answer` at once, or not at all.
fn unanswered_kinds(asked: Event, answer: impl Fn(&str) -> Option<Event>) -> Vec<&'static str> {
    let mut core = core_from((settings(), knows_steve()));
    let start = Instant::now();
    core.handle(account_login("TIDEWATERRRRRRRR"), start);
    let mut events = vec![Event::Connected(Side::Minecraft), asked];
    let mut kinds = Vec::new();
    for ms in (0..=11_000).step_by(100) {
        events.push(Event::Tick);
        while !events.is_empty() {
            for action in core.handle(events.remove(0), start + Duration::from_millis(ms)) {
                match action {
                    Action::LineUnanswered { kind } => kinds.push(kind),
                    Action::SendInGame(text) => events.extend(answer(&text)),
                    _ => {}
                }
            }
        }
    }
    kinds
}

#[test]
fn a_chat_line_of_the_bridge_itself_that_gets_no_answer_is_logged_with_its_kind() {
    let status = || line("Guild > [VIP] Steve [Member]: !status");
    let shown = |text: &str| text.strip_prefix("gc ").map(echo);
    let only = |shown_line: &'static str| {
        move |text: &str| text.starts_with(shown_line).then(|| shown(text)).flatten()
    };
    assert_eq!(unanswered_kinds(status(), |_| None), ["gc", "gc"]);
    assert_eq!(unanswered_kinds(status(), only("gc Bridge")), ["gc"]);
    assert_eq!(unanswered_kinds(status(), only("gc Hypixel")), ["gc"]);
    assert!(unanswered_kinds(status(), shown).is_empty());
}

// A member's message and a reaction line have log lines of their own.
#[test]
fn an_unanswered_line_that_the_log_names_already_is_not_logged_as_the_bridges_own() {
    let mut bridge = Bridge::with_line();
    bridge.fire(0, 7);
    let mut actions = bridge.handle(WAIT, Event::Tick);
    bridge.handle(WAIT + 10, discord("Alice", "one"));
    for ms in [4000, 8000, 12_000] {
        actions.extend(bridge.handle(WAIT + ms, Event::Tick));
    }
    let reasons: Vec<_> = (actions.iter())
        .filter_map(|action| match action {
            Action::MessageLost(lost) => Some(lost.reason),
            Action::ReactionLineDone(done) => done.lost,
            Action::LineUnanswered { .. } => panic!("logged twice"),
            _ => None,
        })
        .collect();
    assert_eq!(reasons, [LostReason::NoAnswer; 2]);
}

// No answer comes on a lost connection, so the next session's first line goes at once.
#[test]
fn a_line_in_flight_when_the_connection_drops_fails() {
    let (mut core, now) = settled_core();
    let at = |ms| now + Duration::from_millis(ms);
    let one = NonZeroU64::new(1).unwrap();
    assert_eq!(
        core.handle(discord_with_id(1, "one"), now),
        [gc("Alice: one")]
    );
    let lost = core.handle(Event::Disconnected(Side::Minecraft), at(500));
    assert!(lost.contains(&rejected(one)), "{lost:?}");
    let connected = core.handle(Event::Connected(Side::Minecraft), at(1500));
    assert_eq!(sends(connected), [limbo()]);
}
