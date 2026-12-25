use super::*;

pub(super) const REPEATED: &str =
    "-# Hypixel refused this message because it repeats the last one. Change it and send it again.";
pub(super) const REFUSED: &str = "-# Hypixel refused this message, so the game didn't get it.";
pub(super) const TOO_MANY_AT_ONCE: &str =
    "-# Too many messages at once, so the game didn't get this one. Send it again in a moment.";
pub(super) const DISCONNECTED: &str =
    "-# The connection to Hypixel was lost, so the game may not have this message.";
pub(super) const TOO_OLD: &str =
    "-# This message waited too long, so the game didn't get it. Send it again.";

pub(super) fn lost_reply(id: u64, text: &str) -> Action {
    Action::Reply {
        channel: GUILD_CHANNEL,
        message: NonZeroU64::new(id).unwrap(),
        card: Card {
            color: None,
            head: None,
            waits: None,
            sections: vec![text.into()],
            buttons: Vec::new(),
            footnote: None,
            spaced: false,
        },
    }
}

fn from_member(member: u64, id: u64, content: &str) -> Event {
    Event::DiscordMessage(Box::new(DiscordMessage {
        id: NonZeroU64::new(id).unwrap(),
        user: NonZeroU64::new(member).unwrap(),
        ..message(content)
    }))
}

// The reactions and the replies of the steps, each with its time in milliseconds.
fn answers(core: &mut Core, now: Instant, steps: Vec<(u64, Event)>) -> Vec<Action> {
    (steps.into_iter())
        .flat_map(|(ms, event)| core.handle(event, now + Duration::from_millis(ms)))
        .filter(|action| matches!(action, Action::AddReaction { .. } | Action::Reply { .. }))
        .collect()
}

// Each loss starts after the first line of the message went out at 0 ms.
#[test]
fn a_lost_message_gets_one_reply_that_says_why() {
    let losses = || {
        [
            (
                "repeat",
                vec![(100, line(REPEAT)), (600, Event::Tick), (700, line(REPEAT))],
                Some(REPEATED),
            ),
            (
                "refused",
                vec![(
                    100,
                    line("You cannot send guild chat with your guild chat disabled!"),
                )],
                Some(REFUSED),
            ),
            (
                "too fast",
                vec![
                    (100, line(TOO_FAST)),
                    (600, Event::Tick),
                    (700, line(TOO_FAST)),
                ],
                Some(TOO_MANY_AT_ONCE),
            ),
            (
                "too old",
                vec![
                    (100, line(TOO_FAST)),
                    (200, Event::Disconnected(Side::Minecraft)),
                    (15_000, Event::Tick),
                ],
                Some(TOO_OLD),
            ),
            (
                "disconnected",
                vec![(100, Event::Disconnected(Side::Minecraft))],
                Some(DISCONNECTED),
            ),
            ("no answer", vec![(3000, Event::Tick)], None),
            (
                "stopping",
                // The refused line waits for its second try.
                vec![
                    (100, line(TOO_FAST)),
                    (200, Event::ShuttingDown(StopReason::Sigterm)),
                ],
                None,
            ),
        ]
    };
    let in_parts = format!("{} {}", "a".repeat(240), "b".repeat(20));
    for content in ["hi", &in_parts] {
        for (loss, mut steps, text) in losses() {
            let (mut core, now) = settled_core();
            core.handle(discord_with_id(1, content), now);
            steps.extend([(20_000, Event::Tick), (40_000, Event::Tick)]);
            let mut expected = vec![rejected(NonZeroU64::new(1).unwrap())];
            expected.extend(text.map(|text| lost_reply(1, text)));
            assert_eq!(
                answers(&mut core, now, steps),
                expected,
                "{loss}: {content}"
            );
        }
    }
}

// Messages that wait for a lost connection fail as too old, 15 seconds after they were written.
#[test]
fn a_member_gets_one_reply_a_minute_for_lost_messages() {
    let (mut core, now) = settled_core();
    core.handle(Event::Disconnected(Side::Minecraft), now);
    let steps = vec![
        (0, from_member(9, 1, "one")),
        (0, from_member(9, 2, "two")),
        (0, from_member(8, 3, "three")),
        (15_000, Event::Tick),
        (59_999, from_member(9, 4, "four")),
        (74_999, Event::Tick),
        (75_000, from_member(9, 5, "five")),
        (90_000, Event::Tick),
    ];
    let error = |id| rejected(NonZeroU64::new(id).unwrap());
    assert_eq!(
        answers(&mut core, now, steps),
        [
            error(1),
            lost_reply(1, TOO_OLD),
            error(2),
            error(3),
            lost_reply(3, TOO_OLD),
            error(4),
            error(5),
            lost_reply(5, TOO_OLD),
        ]
    );
}

// The missing answer gave no reply, so the next lost message still gets one.
#[test]
fn a_lost_message_without_a_reply_starts_no_wait() {
    let (mut core, now) = settled_core();
    let steps = vec![
        (0, discord_with_id(1, "one")),
        (3000, Event::Tick),
        (4000, discord_with_id(2, "two")),
        (4100, line(REPEAT)),
        (4600, Event::Tick),
        (4700, line(REPEAT)),
    ];
    let error = |id| rejected(NonZeroU64::new(id).unwrap());
    assert_eq!(
        answers(&mut core, now, steps),
        [error(1), error(2), lost_reply(2, REPEATED)]
    );
}
