// Hypixel refuses a line that is similar to one of the last lines, and lets it through with an
// ending of about a fifth of its length. A live test on 2026-12-25 measured the lengths.
use super::fun::{fun_core, steve_types};
use super::*;

// The lines that Steve's !pick brings into the game when Hypixel calls its answer a repeat and
// shows the second try.
fn tries(core: &mut Core, options: &str, now: Instant) -> Vec<String> {
    tries_of(core, steve_types(&format!("!pick {options}")), now)
}

// The same for the command of this event.
pub(super) fn tries_of(core: &mut Core, command: Event, now: Instant) -> Vec<String> {
    let mut events = vec![(0, command)];
    events.extend((1..=4).map(|second| (second, Event::Tick)));
    let mut tries = Vec::new();
    while !events.is_empty() {
        let (second, event) = events.remove(0);
        for action in sends(core.handle(event, now + Duration::from_secs(second))) {
            let Action::SendInGame(text) = action else {
                unreachable!();
            };
            let answer = if tries.is_empty() {
                line(REPEAT)
            } else {
                echo(text.strip_prefix("gc ").expect("a line of guild chat"))
            };
            events.insert(0, (second + 1, answer));
            tries.push(text);
        }
    }
    tries
}

#[test]
fn the_second_try_of_a_repeated_reply_ends_with_dots_by_its_length() {
    for (length, ending) in [
        (19, " ....."),
        (39, " ........."),
        (83, " ................"),
        (199, " ....................................."),
    ] {
        let option = "a".repeat(length - "Steve, I pick .".len());
        let reply = format!("gc Steve, I pick {option}.");
        assert_eq!(reply.len(), "gc ".len() + length);
        let (mut core, now) = fun_core(settings(), &[(2, 0)]);
        assert_eq!(
            tries(&mut core, &format!("{option}, Slayer"), now),
            [reply.clone(), format!("{reply}{ending}")],
            "{length}"
        );
    }
}

#[test]
fn each_second_try_ends_with_another_sign() {
    let (mut core, now) = fun_core(settings(), &[(2, 0); 4]);
    let reply = "gc Steve, I pick Slayer.";
    for (seconds, ending) in [
        (0, " ....."),
        (10, " ,,,,,"),
        (20, " '''''"),
        (30, " ....."),
    ] {
        assert_eq!(
            tries(
                &mut core,
                "Slayer, Dungeons",
                now + Duration::from_secs(seconds)
            ),
            [reply.to_string(), format!("{reply}{ending}")],
            "{seconds}"
        );
    }
}

// The answer has 245 characters, so its ending has 46 dots. The line limit of 255 bytes leaves 208
// bytes for the answer in front of the space and the dots.
#[test]
fn a_reply_at_the_line_limit_is_cut_and_keeps_its_whole_ending() {
    let (mut core, now) = fun_core(settings(), &[(2, 0)]);
    let option = "a".repeat(230);
    assert_eq!(
        tries(&mut core, &format!("{option}, Slayer"), now),
        [
            format!("gc Steve, I pick {option}."),
            format!("gc Steve, I pick {} {}", "a".repeat(191), ".".repeat(46)),
        ]
    );
}
