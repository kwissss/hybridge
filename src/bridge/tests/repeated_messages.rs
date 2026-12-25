// Hypixel refuses a member's line that is similar to one of the last lines, so the line goes
// again once, with the ending that a repeated reply gets.
use super::lost_replies::{REPEATED, TOO_OLD, lost_reply};
use super::*;

fn at(now: Instant, ms: u64) -> Instant {
    now + Duration::from_millis(ms)
}

fn run(core: &mut Core, now: Instant, steps: Vec<(Event, u64, Vec<Action>)>) {
    for (step, (event, ms, expected)) in steps.into_iter().enumerate() {
        let at = at(now, ms);
        assert_eq!(
            without_saves(without_alerts(core.handle(event, at))),
            expected,
            "step {step}"
        );
    }
}

// "Alice: gg" has 9 characters, and 0.18 of 9 rounds up to 2, so the ending has 3 dots.
#[test]
fn a_repeated_message_goes_again_once_with_an_ending_and_gets_no_reaction() {
    let (mut core, now) = settled_core();
    let steps = vec![
        (discord_with_id(1, "gg"), 0, vec![gc("Alice: gg")]),
        (line(REPEAT), 100, vec![]),
        (Event::Tick, 499, vec![]),
        (Event::Tick, 500, vec![gc("Alice: gg ...")]),
        (
            echo("Alice: gg ..."),
            600,
            vec![Action::RelayedToGame(Chat::Guild)],
        ),
        (Event::Tick, 10_000, vec![]),
    ];
    run(&mut core, now, steps);
}

#[test]
fn a_second_refusal_of_a_repeated_message_gives_the_error_reaction() {
    let (mut core, now) = settled_core();
    let one = NonZeroU64::new(1).unwrap();
    let steps = vec![
        (discord_with_id(1, "gg"), 0, vec![gc("Alice: gg")]),
        (line(REPEAT), 100, vec![]),
        (Event::Tick, 500, vec![gc("Alice: gg ...")]),
        (
            line(REPEAT),
            600,
            vec![
                rejected(one),
                lost(one, LostReason::Repeat),
                lost_reply(1, REPEATED),
            ],
        ),
        (Event::Tick, 10_000, vec![]),
    ];
    run(&mut core, now, steps);
}

// The first part has 159 characters, and 0.18 of 159 rounds up to 29, so its ending has 30 dots.
// The ending stands ahead of the marker, which Pridge needs at the end of the part.
#[test]
fn a_repeated_part_goes_again_ahead_of_the_parts_after_it() {
    let (mut core, now) = settled_core();
    let a = "a".repeat(150);
    let b = "b".repeat(150);
    let dots = ".".repeat(30);
    let steps = vec![
        (
            discord_with_id(1, &format!("{a} {b}")),
            0,
            vec![gc(&format!("Alice: {a} ➩"))],
        ),
        (line(REPEAT), 100, vec![]),
        (Event::Tick, 500, vec![gc(&format!("Alice: {a} {dots} ➩"))]),
        (echo(&format!("Alice: {a} {dots} ➩")), 600, vec![]),
        (Event::Tick, 1000, vec![gc(&format!("➩{b}"))]),
        (
            echo(&format!("➩{b}")),
            1100,
            vec![Action::RelayedToGame(Chat::Guild)],
        ),
        (Event::Tick, 10_000, vec![]),
    ];
    run(&mut core, now, steps);
}

// "gc Alice: ", 240 letters, and " ➩" make 254 of the 255 characters of a line, so no ending fits,
// and no letter of the member is cut for one.
#[test]
fn a_repeated_part_without_room_for_the_ending_is_not_sent_again() {
    let (mut core, now) = settled_core();
    let one = NonZeroU64::new(1).unwrap();
    let a = "a".repeat(240);
    let steps = vec![
        (
            discord_with_id(1, &format!("{a} bbbbbbbbbb")),
            0,
            vec![gc(&format!("Alice: {a} ➩"))],
        ),
        (
            line(REPEAT),
            100,
            vec![
                rejected(one),
                lost(one, LostReason::Repeat),
                lost_reply(1, REPEATED),
            ],
        ),
        (Event::Tick, 500, vec![]),
        (Event::Tick, 10_000, vec![]),
    ];
    run(&mut core, now, steps);
}

// "➩bbbbbbbbbb" has 11 characters, and 0.18 of 11 rounds up to 2, so the ending has 3 dots.
#[test]
fn a_repeated_last_part_goes_again_and_the_message_counts_once() {
    let (mut core, now) = settled_core();
    let a = "a".repeat(240);
    let steps = vec![
        (
            discord_with_id(1, &format!("{a} bbbbbbbbbb")),
            0,
            vec![gc(&format!("Alice: {a} ➩"))],
        ),
        (echo(&format!("Alice: {a} ➩")), 100, vec![]),
        (Event::Tick, 500, vec![gc("➩bbbbbbbbbb")]),
        (line(REPEAT), 600, vec![]),
        (Event::Tick, 1000, vec![gc("➩bbbbbbbbbb ...")]),
        (
            echo("➩bbbbbbbbbb ..."),
            1100,
            vec![Action::RelayedToGame(Chat::Guild)],
        ),
    ];
    run(&mut core, now, steps);
}

// The second try waits for the connection, and the message was written at 0 ms.
#[test]
fn a_second_try_is_too_old_15_seconds_after_the_message_was_written() {
    let (mut core, now) = settled_core();
    let one = NonZeroU64::new(1).unwrap();
    let steps = vec![
        (discord_with_id(1, "gg"), 0, vec![gc("Alice: gg")]),
        (line(REPEAT), 100, vec![]),
    ];
    run(&mut core, now, steps);
    core.handle(Event::Disconnected(Side::Minecraft), at(now, 200));
    let steps = vec![
        (Event::Tick, 14_999, vec![]),
        (
            Event::Tick,
            15_000,
            vec![
                rejected(one),
                lost(one, LostReason::TooOld),
                lost_reply(1, TOO_OLD),
            ],
        ),
    ];
    run(&mut core, now, steps);
}
