use super::*;

const REPEAT: &str = "You cannot say the same message twice!";

#[test]
fn a_late_rejection_drops_only_the_message_that_caused_it() {
    let (mut core, now) = settled_core();
    let at = |ms| now + Duration::from_millis(ms);
    let [one, two] = [1, 2].map(|id| NonZeroU64::new(id).unwrap());
    let a = "a".repeat(240);
    let b = "b".repeat(20);
    let steps = [
        (
            discord_with_id(1, &format!("{a} {b}")),
            0,
            vec![gc(&format!("Alice: {a} ➩")), waiting(one)],
        ),
        (discord_with_id(2, "two"), 10, vec![waiting(two)]),
        (Event::Tick, 1000, vec![]),
        (Event::Tick, 1500, vec![]),
        (
            line(REPEAT),
            1600,
            vec![
                rejected(one),
                not_waiting(one),
                gc("Alice: two"),
                not_waiting(two),
            ],
        ),
        (
            echo("Alice: two"),
            2000,
            vec![Action::RelayedToGame(Chat::Guild)],
        ),
        (Event::Tick, 5000, vec![]),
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
    let [one, two] = [1, 2].map(|id| NonZeroU64::new(id).unwrap());
    let steps = [
        (discord_with_id(1, "one"), 0, vec![gc("Alice: one")]),
        (discord_with_id(2, "two"), 10, vec![waiting(two)]),
        (Event::Tick, 1000, vec![]),
        (Event::Tick, 2999, vec![]),
        (
            Event::Tick,
            3000,
            vec![rejected(one), gc("Alice: two"), not_waiting(two)],
        ),
        // An answer after the wait is the next line's.
        (
            echo("Alice: two"),
            3100,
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
