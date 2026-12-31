use super::boop::{BOOPED, slash_boop};
use super::lost_replies::{TOO_MANY_AT_ONCE, lost_reply};
use super::moderation::{officer_slash, result, slash_interaction};
use super::*;

const UNMUTED: &str = "[MVP+] TIDEWATERRRRRRRR has unmuted [VIP] Steve";
const COMMANDS_TOO_FAST: &str = "Hypixel got commands too fast. Try again in a few seconds.";
const MESSAGES_TOO_FAST: &str = "Hypixel got messages too fast. Try again in a few seconds.";

// Hypixel shows each refusal for speed in red.
fn red(text: &str) -> Event {
    Event::ChatLine(ChatText {
        text: text.into(),
        colors: vec![(0, 0xFF5555)],
        sender: None,
    })
}

// The second refusal fails the message at once, without the wait for an answer.
#[test]
fn a_message_refused_for_speed_goes_again_once_half_a_second_later() {
    let cases = [
        ("captured: too fast", TOO_FAST),
        ("captured: too many commands", TOO_MANY),
        ("captured: excessive spam", SPAM),
    ];
    for (label, refusal) in cases {
        let (mut core, now) = settled_core();
        let at = |ms| now + Duration::from_millis(ms);
        assert_eq!(
            sends(core.handle(discord("Alice", "hi"), now)),
            [gc("Alice: hi")],
            "{label}"
        );
        assert_eq!(core.handle(red(refusal), now), [], "{label}");
        assert_eq!(core.handle(Event::Tick, at(499)), [], "{label}");
        assert_eq!(
            core.handle(Event::Tick, at(500)),
            [gc("Alice: hi")],
            "{label}"
        );
        assert_eq!(
            core.handle(red(refusal), at(500)),
            [
                rejected(MESSAGE_ID),
                lost(MESSAGE_ID, LostReason::TooFast),
                lost_reply(1000, TOO_MANY_AT_ONCE)
            ],
            "{label}"
        );
        assert_eq!(sends(core.handle(Event::Tick, at(10_000))), [], "{label}");
    }
}

// The officer gets the same plain words as a boop does.
#[test]
fn a_guild_command_refused_for_speed_goes_again_once_before_it_fails() {
    let cases = [
        ("captured: too fast", TOO_FAST, COMMANDS_TOO_FAST),
        ("captured: too many commands", TOO_MANY, COMMANDS_TOO_FAST),
        ("captured: excessive spam", SPAM, MESSAGES_TOO_FAST),
    ];
    for (label, refusal, answer) in cases {
        let (mut core, now) = settled_core();
        let at = |secs| now + Duration::from_secs(secs);
        let unmute = || Action::SendInGame("g unmute Steve".into());
        assert_eq!(
            sends(core.handle(officer_slash("unmute", &["Steve"], "t1"), now)),
            [unmute()],
            "{label}"
        );
        assert_eq!(core.handle(red(refusal), now), [], "{label}");
        assert_eq!(core.handle(Event::Tick, at(1)), [unmute()], "{label}");
        assert_eq!(
            core.handle(red(refusal), at(1))[..2],
            [
                result(slash_interaction("t1"), "Unmute", answer, RED),
                entry_at(
                    "Unmute",
                    answer,
                    RED,
                    None,
                    &[("Player", "Steve"), ("By", "<@7>")],
                    4
                ),
            ],
            "{label}"
        );
        assert_eq!(sends(core.handle(Event::Tick, at(10))), [], "{label}");
    }
}

// Hypixel answers in order, so a refusal after the next line went out is still the command's.
#[test]
fn a_late_refusal_as_too_fast_sends_the_command_again_and_leaves_the_next_line() {
    let (mut core, now) = settled_core();
    let at = |ms| now + Duration::from_millis(ms);
    let one = NonZeroU64::new(1).unwrap();
    let unmute = || Action::SendInGame("g unmute Steve".into());
    let steps = [
        (officer_slash("unmute", &["Steve"], "t1"), 0, vec![unmute()]),
        (discord_with_id(1, "hi"), 10, vec![]),
        (Event::Tick, 1000, vec![gc("Alice: hi")]),
        (line(TOO_FAST), 1100, vec![]),
        (echo("Alice: hi"), 1200, vec![]),
        (Event::Tick, 2000, vec![unmute()]),
    ];
    let mut actions = Vec::new();
    for (step, (event, ms, expected)) in steps.into_iter().enumerate() {
        let handled = core.handle(event, at(ms));
        let sent: Vec<&Action> = (handled.iter())
            .filter(|action| matches!(action, Action::SendInGame(_)))
            .collect();
        assert_eq!(sent, expected.iter().collect::<Vec<_>>(), "step {step}");
        actions.extend(handled);
    }
    assert!(!actions.contains(&rejected(one)), "{actions:?}");
    assert!(
        actions.contains(&Action::RelayedToGame(Chat::Guild)),
        "{actions:?}"
    );
    let answered = core.handle(line(UNMUTED), at(2100));
    assert!(
        answered.iter().any(|action| matches!(
            action,
            Action::EditResponse { card, .. } if card.color == Some(GREEN)
        )),
        "{answered:?}"
    );
}

#[test]
fn a_late_second_refusal_as_too_fast_fails_the_command_and_leaves_the_next_line() {
    let (mut core, now) = settled_core();
    let at = |ms| now + Duration::from_millis(ms);
    let two = NonZeroU64::new(2).unwrap();
    core.handle(officer_slash("unmute", &["Steve"], "t1"), now);
    core.handle(discord_with_id(1, "one"), at(10));
    core.handle(Event::Tick, at(1000));
    core.handle(line(TOO_FAST), at(1100));
    core.handle(echo("Alice: one"), at(1200));
    core.handle(discord_with_id(2, "two"), at(1300));
    core.handle(Event::Tick, at(2000));
    assert_eq!(
        sends(core.handle(Event::Tick, at(3000))),
        [gc("Alice: two")]
    );
    let refused = core.handle(line(TOO_FAST), at(3100));
    assert_eq!(
        refused[0],
        result(slash_interaction("t1"), "Unmute", COMMANDS_TOO_FAST, RED)
    );
    assert!(!refused.contains(&rejected(two)), "{refused:?}");
    let echoed = core.handle(echo("Alice: two"), at(3200));
    assert!(
        echoed.contains(&Action::RelayedToGame(Chat::Guild)),
        "{echoed:?}"
    );
}

// A refusal is no online list, so without the retry's end the answer would wait for the reply
// timeout, and the second refusal could fail the next command instead.
#[test]
fn an_online_read_refused_for_speed_twice_fails_at_once_and_leaves_the_next_command() {
    let (mut core, now) = settled_core_with(knows_steve());
    let at = |ms| now + Duration::from_millis(ms);
    let online = || Action::SendInGame("g online".into());
    let unmute = || Action::SendInGame(format!("g unmute {STEVE}"));
    let steps = [
        (
            line("Guild > [VIP] Steve [Member]: !online"),
            0,
            vec![online()],
        ),
        (officer_slash("unmute", &["Steve"], "t1"), 10, vec![]),
        (red(TOO_FAST), 100, vec![]),
        (Event::Tick, 500, vec![online()]),
        (Event::Tick, 1000, vec![unmute()]),
    ];
    for (step, (event, ms, expected)) in steps.into_iter().enumerate() {
        assert_eq!(sends(core.handle(event, at(ms))), expected, "step {step}");
    }
    let refused = core.handle(red(TOO_FAST), at(1100));
    assert!(
        !refused
            .iter()
            .any(|action| matches!(action, Action::EditResponse { .. })),
        "{refused:?}"
    );
    assert_eq!(
        sends_over_time(&mut core, refused, at(1100)),
        [gc(
            "Hypixel got commands too fast. Try again in a few seconds."
        )]
    );
    let answered = core.handle(line(UNMUTED), at(7000));
    assert!(
        answered.iter().any(|action| matches!(
            action,
            Action::EditResponse { card, .. } if card.color == Some(GREEN)
        )),
        "{answered:?}"
    );
}

// Hypixel answers a line within the answer wait, so a command that went out longer ago got its
// reply, read or not, and a refusal for speed belongs to the chat line after it.
#[test]
fn a_refusal_long_after_an_unanswered_command_sends_the_chat_line_again() {
    let (mut core, now) = settled_core();
    let at = |ms| now + Duration::from_millis(ms);
    let one = NonZeroU64::new(1).unwrap();
    let unmute = || Action::SendInGame("g unmute Steve".into());
    let steps = [
        (officer_slash("unmute", &["Steve"], "t1"), 0, vec![unmute()]),
        (discord_with_id(1, "hi"), 4000, vec![gc("Alice: hi")]),
        (red(TOO_FAST), 4100, vec![]),
        (Event::Tick, 4600, vec![gc("Alice: hi")]),
    ];
    let mut actions = Vec::new();
    for (step, (event, ms, expected)) in steps.into_iter().enumerate() {
        let handled = core.handle(event, at(ms));
        let sent: Vec<&Action> = (handled.iter())
            .filter(|action| matches!(action, Action::SendInGame(_)))
            .collect();
        assert_eq!(sent, expected.iter().collect::<Vec<_>>(), "step {step}");
        actions.extend(handled);
    }
    actions.extend(core.handle(echo("Alice: hi"), at(4700)));
    assert!(!actions.contains(&rejected(one)), "{actions:?}");
    assert!(
        actions.contains(&Action::RelayedToGame(Chat::Guild)),
        "{actions:?}"
    );
}

const SPEED_REFUSALS: [&str; 3] = [TOO_FAST, TOO_MANY, SPAM];

fn logged(refusal: &str) -> Action {
    Action::LogUnhandled {
        line: refusal.into(),
        count: 1,
    }
}

// The command went out as the last line, and no chat line came after it.
#[test]
fn a_speed_refusal_after_the_last_command_finished_is_logged_and_sends_nothing_again() {
    type Make = fn() -> Event;
    let boop: Make = || slash_boop("alex");
    let unmute: Make = || officer_slash("unmute", &["Steve"], "t1");
    let cases: [(&str, Make, u64, Make); 3] = [
        ("answered boop", boop, 100, || line(BOOPED)),
        ("answered unmute", unmute, 100, || line(UNMUTED)),
        ("boop without an answer", boop, 10_000, || Event::Tick),
    ];
    for (label, command, finished, finish) in cases {
        for refusal in SPEED_REFUSALS {
            for wait in [100, 20_000] {
                let label = format!("{label}, {refusal}, {wait} ms later");
                let (mut core, now) = settled_core();
                let at = |ms| now + Duration::from_millis(ms);
                assert_eq!(sends(core.handle(command(), now)).len(), 1, "{label}");
                assert_ne!(core.handle(finish(), at(finished)), [], "{label}");
                let refused = finished + wait;
                let mut actions = core.handle(red(refusal), at(refused));
                actions.extend(core.handle(Event::Tick, at(refused + 1000)));
                actions.retain(|action| {
                    matches!(action, Action::LogUnhandled { .. } | Action::SendInGame(_))
                });
                assert_eq!(actions, [logged(refusal)], "{label}");
            }
        }
    }
}

// No guild command waits for the answer to `limbo`, so the refusal can only be its.
#[test]
fn limbo_refused_for_speed_right_after_its_send_goes_again() {
    for refusal in SPEED_REFUSALS {
        let mut core = core_from(settings());
        let now = Instant::now();
        let at = |ms| now + Duration::from_millis(ms);
        let connected = core.handle(Event::Connected(Side::Minecraft), now);
        assert_eq!(sends(connected), [limbo()], "{refusal}");
        assert_eq!(core.handle(red(refusal), at(100)), [], "{refusal}");
        assert_eq!(sends(core.handle(Event::Tick, at(500))), [limbo()]);
    }
}
