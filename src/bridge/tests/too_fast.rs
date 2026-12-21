use super::moderation::{officer_slash, result, slash_interaction};
use super::*;

const TOO_FAST: &str = "You are sending commands too fast! Please slow down.";
const UNMUTED: &str = "[MVP+] TIDEWATERRRRRRRR has unmuted [VIP] Steve";

#[test]
fn a_message_refused_as_too_fast_goes_again_once_a_second_later() {
    let (mut core, now) = settled_core();
    let at = |secs| now + Duration::from_secs(secs);
    assert_eq!(
        sends(core.handle(discord("Alice", "hi"), now)),
        [gc("Alice: hi")]
    );
    assert_eq!(core.handle(line(TOO_FAST), now), []);
    assert_eq!(core.handle(Event::Tick, at(1)), [gc("Alice: hi")]);
    assert_eq!(core.handle(line(TOO_FAST), at(1)), [rejected(MESSAGE_ID)]);
    assert_eq!(sends(core.handle(Event::Tick, at(10))), []);
}

#[test]
fn a_guild_command_refused_as_too_fast_goes_again_once_before_it_fails() {
    let (mut core, now) = settled_core();
    let at = |secs| now + Duration::from_secs(secs);
    let unmute = || Action::SendInGame("g unmute Steve".into());
    assert_eq!(
        sends(core.handle(officer_slash("unmute", &["Steve"], "t1"), now)),
        [unmute()]
    );
    assert_eq!(core.handle(line(TOO_FAST), now), []);
    assert_eq!(core.handle(Event::Tick, at(1)), [unmute()]);
    assert_eq!(
        core.handle(line(TOO_FAST), at(1))[..2],
        [
            result(slash_interaction("t1"), "Unmute", TOO_FAST, RED),
            entry_at(
                "Unmute",
                TOO_FAST,
                RED,
                None,
                &[("Player", "Steve"), ("By", "<@7>")],
                4
            ),
        ]
    );
    assert_eq!(sends(core.handle(Event::Tick, at(10))), []);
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
        result(slash_interaction("t1"), "Unmute", TOO_FAST, RED)
    );
    assert!(!refused.contains(&rejected(two)), "{refused:?}");
    let echoed = core.handle(echo("Alice: two"), at(3200));
    assert!(
        echoed.contains(&Action::RelayedToGame(Chat::Guild)),
        "{echoed:?}"
    );
}
