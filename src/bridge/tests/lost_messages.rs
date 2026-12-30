use super::*;

// The channel, the message ID, the chat, and the reason of each lost message.
type Lost = (NonZeroU64, u64, Chat, &'static str);

fn losses(actions: Vec<Action>) -> Vec<Lost> {
    (actions.into_iter())
        .filter_map(|action| match action {
            Action::MessageLost(LostMessage {
                message,
                chat,
                reason,
            }) => Some((message.channel, message.message.get(), chat, reason.name())),
            _ => None,
        })
        .collect()
}

fn in_guild_chat(id: u64, reason: &'static str) -> Lost {
    (GUILD_CHANNEL, id, Chat::Guild, reason)
}

fn in_parts() -> String {
    format!("{} {}", "a".repeat(240), "b".repeat(20))
}

// The messages that the core loses in the steps, each with its time in milliseconds.
fn lost_in(core: &mut Core, now: Instant, steps: Vec<(u64, Event)>) -> Vec<Lost> {
    (steps.into_iter())
        .flat_map(|(ms, event)| losses(core.handle(event, now + Duration::from_millis(ms))))
        .collect()
}

#[derive(Clone, Copy)]
enum Step {
    Line(&'static str),
    Tick,
    Disconnect,
}

impl Step {
    fn event(self) -> Event {
        match self {
            Step::Line(text) => line(text),
            Step::Tick => Event::Tick,
            Step::Disconnect => Event::Disconnected(Side::Minecraft),
        }
    }
}

// A label, the steps with their times in milliseconds, and the reason.
type Way = (&'static str, Vec<(u64, Step)>, &'static str);

// Each way starts after the first line of the message went out at 0 ms.
#[test]
fn each_way_to_lose_a_message_gives_its_reason_once() {
    let mut ways: Vec<Way> = vec![
        (
            "repeat",
            vec![
                (100, Step::Line(REPEAT)),
                (600, Step::Tick),
                (700, Step::Line(REPEAT)),
            ],
            "repeat",
        ),
        ("no answer", vec![(3000, Step::Tick)], "no_answer"),
        ("disconnect", vec![(100, Step::Disconnect)], "disconnected"),
        // The second try waits for the connection until it is too old.
        (
            "too old",
            vec![
                (100, Step::Line(TOO_FAST)),
                (200, Step::Disconnect),
                (15_000, Step::Tick),
            ],
            "too_old",
        ),
    ];
    for refusal in [TOO_FAST, TOO_MANY, SPAM] {
        let steps = vec![
            (100, Step::Line(refusal)),
            (600, Step::Tick),
            (700, Step::Line(refusal)),
        ];
        ways.push((refusal, steps, "too_fast"));
    }
    for refusal in REJECTIONS.into_iter().filter(|text| *text != REPEAT) {
        ways.push((refusal, vec![(100, Step::Line(refusal))], "refused"));
    }
    for (way, steps, reason) in ways {
        for content in ["hi".to_string(), in_parts()] {
            let (mut core, now) = settled_core();
            core.handle(discord_with_id(1, &content), now);
            let mut steps: Vec<(u64, Event)> =
                steps.iter().map(|&(ms, step)| (ms, step.event())).collect();
            steps.extend([(20_000, Event::Tick), (40_000, Event::Tick)]);
            assert_eq!(
                lost_in(&mut core, now, steps),
                [in_guild_chat(1, reason)],
                "{way}: {content}"
            );
        }
    }
}

#[test]
fn a_stop_loses_each_queued_message_once() {
    let (mut core, now) = settled_core();
    let officer = Event::DiscordMessage(Box::new(DiscordMessage {
        id: NonZeroU64::new(3).unwrap(),
        channel: OFFICER_CHANNEL,
        ..message("three")
    }));
    let steps = vec![
        (0, discord_with_id(1, &in_parts())),
        (10, discord_with_id(2, &in_parts())),
        (20, officer),
        (30, Event::ShuttingDown(StopReason::Sigterm)),
        (40, Event::Disconnected(Side::Minecraft)),
    ];
    assert_eq!(
        lost_in(&mut core, now, steps),
        [
            in_guild_chat(1, "stopping"),
            in_guild_chat(2, "stopping"),
            (OFFICER_CHANNEL, 3, Chat::Officer, "stopping"),
        ]
    );
}

// The first part goes out at 16.6 seconds, so the second part is too old while the first one
// still waits for its answer.
#[test]
fn a_message_whose_later_part_is_too_old_is_lost_once() {
    let (mut core, now) = settled_core();
    let mut steps: Vec<(u64, Event)> = (1..=5)
        .map(|id| (1000 * (id - 1), discord_with_id(id, "hi")))
        .collect();
    steps.push((4000, discord_with_id(6, &in_parts())));
    steps.extend([4000, 8000, 12_000, 16_000].map(|ms| (ms, Event::Tick)));
    steps.push((16_100, echo("Alice: hi")));
    steps.extend([16_600, 19_000, 20_600, 25_000].map(|ms| (ms, Event::Tick)));
    let unanswered = (1..=4).map(|id| in_guild_chat(id, "no_answer"));
    let expected: Vec<Lost> = unanswered.chain([in_guild_chat(6, "too_old")]).collect();
    assert_eq!(lost_in(&mut core, now, steps), expected);
}

#[test]
fn a_delivered_message_is_not_lost() {
    let (mut core, now) = settled_core();
    let steps = vec![
        (0, discord_with_id(1, &in_parts())),
        (100, echo(&format!("Alice: {} ➩", "a".repeat(240)))),
        (500, Event::Tick),
        // A second try that the game shows.
        (600, line(TOO_FAST)),
        (1100, Event::Tick),
        (1200, echo(&format!("➩{}", "b".repeat(20)))),
        (5000, Event::Tick),
        (20_000, Event::Disconnected(Side::Minecraft)),
        (20_100, Event::ShuttingDown(StopReason::Sigterm)),
    ];
    assert_eq!(lost_in(&mut core, now, steps), []);
}
