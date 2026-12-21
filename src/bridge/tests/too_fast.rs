use super::moderation::{officer_slash, result, slash_interaction};
use super::*;

const TOO_FAST: &str = "You are sending commands too fast! Please slow down.";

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
