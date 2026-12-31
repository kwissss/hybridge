// A message that its author deletes on Discord leaves the send queue. The line on its way can still
// show in the game, but its answer changes nothing on Discord.
use super::late_answers::check;
use super::*;

type Steps = Vec<(u64, Event, Vec<Action>)>;

fn id(id: u64) -> NonZeroU64 {
    NonZeroU64::new(id).unwrap()
}

fn deleted(ids: &[u64]) -> Event {
    Event::MessagesDeleted(ids.iter().copied().map(id).collect())
}

fn relayed() -> Vec<Action> {
    vec![Action::RelayedToGame(Chat::Guild)]
}

fn run(steps: Steps) {
    let (mut core, now) = settled_core();
    check(&mut core, now, steps);
}

#[test]
fn a_deleted_message_that_waits_never_goes_out() {
    let reply = Event::DiscordMessage(Box::new(DiscordMessage {
        id: id(3),
        reply_to: Some(Reply {
            author: user("Alice"),
            user: id(7),
            bridge_post: None,
            message: id(2),
        }),
        author: user("Bob"),
        user: id(8),
        ..message("three")
    }));
    run(vec![
        (0, discord_with_id(1, "one"), vec![gc("Alice: one")]),
        (10, discord_with_id(2, "two"), vec![]),
        // The reply of somebody else to it still goes.
        (20, reply, vec![]),
        (30, deleted(&[2]), vec![]),
        (100, echo("Alice: one"), relayed()),
        (500, Event::Tick, vec![gc("Bob [to] Alice: three")]),
        (600, echo("Bob [to] Alice: three"), relayed()),
        (1000, Event::Tick, vec![]),
        (20_000, Event::Tick, vec![]),
    ]);
}

#[test]
fn the_parts_of_a_deleted_message_after_a_sent_one_never_go_out() {
    let a = "a".repeat(240);
    let first = format!("Alice: {a} ➩");
    let content = format!("{a} {}", "b".repeat(20));
    run(vec![
        (0, discord_with_id(1, &content), vec![gc(&first)]),
        (100, echo(&first), vec![]),
        (200, deleted(&[1]), vec![]),
        (500, Event::Tick, vec![]),
        (20_000, Event::Tick, vec![]),
    ]);
}

#[test]
fn several_messages_deleted_at_once_leave_the_queue_together() {
    run(vec![
        (0, discord_with_id(1, "one"), vec![gc("Alice: one")]),
        (10, discord_with_id(2, "two"), vec![]),
        (20, discord_with_id(3, "three"), vec![]),
        (30, discord_with_id(4, "four"), vec![]),
        (40, deleted(&[2, 4]), vec![]),
        (100, echo("Alice: one"), relayed()),
        (500, Event::Tick, vec![gc("Alice: three")]),
        (600, echo("Alice: three"), relayed()),
        (1000, Event::Tick, vec![]),
        (20_000, Event::Tick, vec![]),
    ]);
}

#[test]
fn the_answer_of_a_command_in_a_deleted_message_still_goes_out() {
    run(vec![
        (0, discord_with_id(1, "one"), vec![gc("Alice: one")]),
        (10, discord_with_id(2, "!calc 1 + 1"), vec![]),
        (20, deleted(&[2]), vec![]),
        (100, echo("Alice: one"), relayed()),
        (500, Event::Tick, vec![gc("1 + 1 = 2")]),
    ]);
}

#[test]
fn a_deleted_message_that_waits_for_its_second_try_never_goes_out() {
    for refusal in [TOO_FAST, REPEAT] {
        run(vec![
            (0, discord_with_id(1, "one"), vec![gc("Alice: one")]),
            (100, line(refusal), vec![]),
            (200, deleted(&[1]), vec![]),
            (500, Event::Tick, vec![]),
            (20_000, Event::Tick, vec![]),
        ]);
    }
}

// What the core sends into the game, does to a message on Discord, or counts about it.
fn about_messages(actions: Vec<Action>) -> Vec<Action> {
    (actions.into_iter())
        .filter(|action| {
            matches!(
                action,
                Action::SendInGame(_)
                    | Action::AddReaction { .. }
                    | Action::RemoveReaction { .. }
                    | Action::Reply { .. }
                    | Action::RelayedToGame(_)
                    | Action::MessageLost(_)
                    | Action::AnsweredLate { .. }
                    | Action::LineUnanswered { .. }
            )
        })
        .collect()
}

// Each case has what happens after the delete, and what the core does after the first send.
#[test]
fn a_message_deleted_while_its_answer_is_awaited_gets_no_mark_and_no_second_try() {
    let a = "a".repeat(240);
    let first_part = format!("Alice: {a} ➩");
    let in_parts = format!("{a} {}", "b".repeat(20));
    for (content, first) in [("one", "Alice: one"), (&in_parts, &first_part)] {
        let cases = [
            ("the echo", vec![(100, echo(first))], vec![]),
            ("too fast", vec![(100, line(TOO_FAST))], vec![]),
            ("a repeat", vec![(100, line(REPEAT))], vec![]),
            (
                "another refusal",
                vec![(100, line("Advertising is against the rules."))],
                vec![],
            ),
            (
                "no answer, then a late echo",
                vec![(4000, Event::Tick), (5000, echo(first))],
                vec![Action::LineUnanswered { kind: "gc" }],
            ),
            (
                "a disconnect",
                vec![(100, Event::Disconnected(Side::Minecraft))],
                vec![],
            ),
            (
                "a stop",
                vec![(100, Event::ShuttingDown(StopReason::Sigterm))],
                vec![Action::LineUnanswered { kind: "gc" }],
            ),
        ];
        for (case, answer, expected) in cases {
            let (mut core, now) = settled_core();
            let mut steps = vec![(0, discord_with_id(1, content)), (50, deleted(&[1]))];
            steps.extend(answer);
            steps.extend([6000, 6500, 20_000].map(|ms| (ms, Event::Tick)));
            let actions = (steps.into_iter())
                .flat_map(|(ms, event)| core.handle(event, now + Duration::from_millis(ms)))
                .collect();
            let expected: Vec<Action> = [gc(first)].into_iter().chain(expected).collect();
            assert_eq!(about_messages(actions), expected, "{case}: {content}");
        }
    }
}

// The bridge gave up on the message before the delete, so its reaction is there already.
#[test]
fn a_late_echo_of_a_deleted_message_changes_nothing() {
    let gave_up = vec![rejected(id(1)), lost(id(1), LostReason::NoAnswer)];
    run(vec![
        (0, discord_with_id(1, "one"), vec![gc("Alice: one")]),
        (4000, Event::Tick, gave_up),
        (5000, deleted(&[1]), vec![]),
        (6000, echo("Alice: one"), vec![]),
    ]);
}

// The echo of the deleted message is its own answer, and no other line's.
#[test]
fn the_line_after_a_deleted_message_waits_for_the_answer_to_it() {
    run(vec![
        (0, discord_with_id(1, "one"), vec![gc("Alice: one")]),
        (10, discord_with_id(2, "two"), vec![]),
        (50, deleted(&[1]), vec![]),
        (600, Event::Tick, vec![]),
        (700, echo("Alice: one"), vec![gc("Alice: two")]),
        (800, echo("Alice: two"), relayed()),
    ]);
}
