use super::moderation::{officer_slash, result, slash_interaction};
use super::*;

const TOO_FAST: &str = "You are sending commands too fast! Please slow down.";

#[test]
fn a_message_refused_as_too_fast_goes_again_once_after_a_wider_gap() {
    let (mut core, now) = settled_core();
    let at = |secs| now + Duration::from_secs(secs);
    assert_eq!(
        sends(core.handle(discord("Alice", "hi"), now)),
        [gc("Alice: hi")]
    );
    assert_eq!(core.handle(line(TOO_FAST), now), []);
    assert_eq!(core.handle(Event::Tick, at(1)), []);
    assert_eq!(core.handle(Event::Tick, at(2)), [gc("Alice: hi")]);
    assert_eq!(core.handle(line(TOO_FAST), at(2)), [rejected(MESSAGE_ID)]);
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
    assert_eq!(core.handle(Event::Tick, at(1)), []);
    assert_eq!(core.handle(Event::Tick, at(2)), [unmute()]);
    assert_eq!(
        core.handle(line(TOO_FAST), at(2))[..2],
        [
            result(slash_interaction("t1"), "Unmute", TOO_FAST, RED),
            entry_at(
                "Unmute",
                TOO_FAST,
                RED,
                None,
                &[("Player", "Steve"), ("By", "<@7>")],
                5
            ),
        ]
    );
    assert_eq!(sends(core.handle(Event::Tick, at(10))), []);
}

#[test]
fn lines_go_two_seconds_apart_for_a_minute_after_a_refusal_as_too_fast() {
    let (mut core, now) = settled_core();
    let at = |secs| now + Duration::from_secs(secs);
    core.handle(discord_with_id(1, "one"), now);
    core.handle(line(TOO_FAST), now);
    assert_eq!(core.handle(Event::Tick, at(2)), [gc("Alice: one")]);
    core.handle(echo("Alice: one"), at(2));
    assert_eq!(sends(core.handle(discord_with_id(2, "two"), at(3))), []);
    assert_eq!(sends(core.handle(Event::Tick, at(4))), [gc("Alice: two")]);
    core.handle(echo("Alice: two"), at(4));
    assert_eq!(
        sends(core.handle(discord_with_id(3, "three"), at(60))),
        [gc("Alice: three")]
    );
    core.handle(echo("Alice: three"), at(60));
    assert_eq!(
        sends(core.handle(discord_with_id(4, "four"), at(61))),
        [gc("Alice: four")]
    );
}
