// The run of /g notifications, which ends when the guild join and leave notifications of the
// bridge account are on.
use super::missed_logins::{Answer, DISABLED, WAIT, World};
use super::*;

fn started(answers: &[Answer]) -> World {
    let mut world = World::new();
    world.answers = answers.to_vec();
    world.misses(&["Steve", "Alex", "Bob"]);
    world
}

#[test]
fn the_line_goes_out_again_5_seconds_after_any_answer_but_enabled() {
    let cases: [(&str, &[Answer], &[u64]); 8] = [
        ("captured: off before", &[], &[]),
        ("captured: on already", &[Answer::Framed(DISABLED)], &[5]),
        (
            "captured: a refused second one",
            &[Answer::Framed(DISABLED), Answer::Framed(WAIT)],
            &[5, 5],
        ),
        (
            "captured: a refused first one",
            &[Answer::Framed(WAIT), Answer::Framed(DISABLED)],
            &[5, 5],
        ),
        (
            "captured: on already, in one packet",
            &[Answer::OnePacket(DISABLED)],
            &[5],
        ),
        (
            "captured: refused twice for speed",
            &[Answer::Plain(TOO_FAST), Answer::Plain(TOO_FAST)],
            &[5, 5],
        ),
        (
            "captured: refused for speed",
            &[Answer::Plain(TOO_FAST)],
            &[5],
        ),
        (
            "captured: a mute",
            &[Answer::Plain("Your mute will expire in 6d 23h 59m")],
            &[5],
        ),
    ];
    for (name, answers, pauses) in cases {
        let mut world = started(answers);
        world.wait(120);
        assert_eq!(world.pauses(), pauses, "{name}");
        assert_eq!(world.sent(), pauses.len() + 1, "{name}");
        assert_eq!(world.gave_up(), 0, "{name}");
    }
}

#[test]
fn a_line_without_an_answer_goes_out_again() {
    let mut world = started(&[Answer::Framed(DISABLED), Answer::None]);
    world.wait(120);
    let pauses = world.pauses();
    assert_eq!(pauses.len(), 2, "{pauses:?}");
    // The bridge waits 10 seconds for an answer.
    assert_eq!(pauses, [5, 15]);
}

#[test]
fn a_login_notification_does_not_end_the_run() {
    let mut world = started(&[Answer::Framed(DISABLED)]);
    world.line("Guild > Carl joined.");
    world.wait(20);
    assert_eq!(world.sent(), 2);
}

#[test]
fn a_lost_connection_lets_the_run_go_on_after_the_next_list() {
    let cases: [(&str, &[Answer]); 2] = [
        ("before the first answer", &[Answer::Disconnect]),
        (
            "after the first answer",
            &[Answer::Framed(DISABLED), Answer::Disconnect],
        ),
    ];
    for (name, answers) in cases {
        let mut world = started(answers);
        world.wait(10);
        let before = world.sent();
        assert_eq!(before, answers.len(), "{name}");
        world.wait(60);
        let lists = world.guild_reads;
        world.reconnect();
        assert!(world.guild_reads > lists, "{name}");
        world.wait(60);
        assert_eq!(world.sent(), before + 1, "{name}");
    }
}

// The bridge loses the connection in the 5 seconds between two lines.
#[test]
fn a_connection_lost_between_two_lines_lets_the_run_go_on() {
    let mut world = started(&[Answer::Framed(DISABLED)]);
    world.disconnect();
    world.wait(60);
    assert_eq!(world.sent(), 1);
    world.reconnect();
    assert_eq!(world.sent(), 2);
}

#[test]
fn the_run_ends_after_10_lines_with_one_warning() {
    let mut world = World::new();
    world.then = Answer::Framed(WAIT);
    world.misses(&["Steve", "Alex", "Bob"]);
    world.wait(300);
    assert_eq!(world.sent(), 10);
    assert_eq!(world.pauses(), [5; 9]);
    assert_eq!(world.gave_up(), 1);
}

// Hypixel shows none of the chat lines before the second /g notifications back, so each holds the queue up.
#[test]
fn a_line_that_did_not_go_out_in_time_goes_out_later() {
    let mut world = started(&[Answer::Framed(DISABLED)]);
    // The second /g notifications is due 1 second later.
    world.wait(2);
    world.shows_lines = false;
    for (id, text) in (1..).zip(["one", "two", "three", "four", "five", "six", "seven"]) {
        world.handle(discord_with_id(id, text));
    }
    world.wait(18);
    assert_eq!(world.sent(), 1, "held up");
    world.shows_lines = true;
    world.wait(60);
    // 15 seconds in the queue come after the first 5, and 5 more after them.
    assert_eq!(world.pauses(), [25]);
    assert_eq!(world.gave_up(), 0);
}
