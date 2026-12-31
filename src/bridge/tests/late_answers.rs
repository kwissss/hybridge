use super::marks::list_marks;
use super::*;

fn id(id: u64) -> NonZeroU64 {
    NonZeroU64::new(id).unwrap()
}

// What the core does when the game shows a line of the message that it gave up on.
fn taken_back(message: u64, after: u64) -> Vec<Action> {
    vec![
        Action::RemoveReaction {
            channel: GUILD_CHANNEL,
            message: id(message),
            emoji: ReactionEmoji::Unicode("❌"),
        },
        Action::RelayedToGame(Chat::Guild),
        answered_late(message, after),
    ]
}

fn answered_late(message: u64, after: u64) -> Action {
    Action::AnsweredLate {
        message: MessageRef {
            channel: GUILD_CHANNEL,
            message: id(message),
        },
        after: Duration::from_millis(after),
    }
}

fn gave_up(message: u64) -> Vec<Action> {
    vec![
        rejected(id(message)),
        lost(id(message), LostReason::NoAnswer),
    ]
}

fn gave_up_then_sent(message: u64, next: &str) -> Vec<Action> {
    let mut actions = gave_up(message);
    actions.push(gc(next));
    actions
}

// Each step has its time in milliseconds and what the core does.
pub(super) fn check(core: &mut Core, start: Instant, steps: Vec<(u64, Event, Vec<Action>)>) {
    for (step, (ms, event, expected)) in steps.into_iter().enumerate() {
        let actions = core.handle(event, start + Duration::from_millis(ms));
        assert_eq!(
            without_saves(without_alerts(actions)),
            expected,
            "step {step} at {ms} ms"
        );
    }
}

#[test]
fn a_line_that_comes_back_late_takes_back_the_reaction_and_counts_once() {
    let (mut core, now) = settled_core();
    let steps = vec![
        (0, discord_with_id(1, "one"), vec![gc("Alice: one")]),
        (4000, Event::Tick, gave_up(1)),
        (10_000, echo("Alice: one"), taken_back(1, 10_000)),
        (10_100, echo("Alice: one"), vec![]),
    ];
    check(&mut core, now, steps);
}

// The app can get the error mark between the reaction and the late line.
#[test]
fn a_late_line_takes_back_the_emoji_that_the_message_got() {
    let (mut core, now) = settled_core();
    core.handle(discord_with_id(1, "one"), now);
    let at = |ms| now + Duration::from_millis(ms);
    assert_eq!(
        without_saves(core.handle(Event::Tick, at(4000))),
        gave_up(1)
    );
    list_marks(&mut core, at(4100));
    check(
        &mut core,
        now,
        vec![(5000, echo("Alice: one"), taken_back(1, 5000))],
    );
}

#[test]
fn a_line_that_comes_back_after_the_memory_ended_changes_nothing() {
    for (after, expected) in [(33_999, taken_back(1, 33_999)), (34_000, vec![])] {
        let (mut core, now) = settled_core();
        let steps = vec![
            (0, discord_with_id(1, "one"), vec![gc("Alice: one")]),
            (4000, Event::Tick, gave_up(1)),
            (after, echo("Alice: one"), expected),
        ];
        check(&mut core, now, steps);
    }
}

#[test]
fn a_line_of_a_lost_connection_that_comes_back_changes_nothing() {
    let (mut core, now) = settled_core();
    let at = |ms| now + Duration::from_millis(ms);
    core.handle(discord_with_id(1, "one"), now);
    core.handle(Event::Tick, at(4000));
    core.handle(Event::Disconnected(Side::Minecraft), at(5000));
    core.handle(Event::Connected(Side::Minecraft), at(6000));
    let actions = core.handle(echo("Alice: one"), at(6100));
    assert_eq!(without_saves(without_alerts(actions)), []);
}

#[test]
fn a_late_line_leaves_the_line_in_flight_waiting() {
    let (mut core, now) = settled_core();
    let second = gave_up_then_sent(1, "Alice: two");
    let steps = vec![
        (0, discord_with_id(1, "one"), vec![gc("Alice: one")]),
        (10, discord_with_id(2, "two"), vec![]),
        (20, discord_with_id(3, "three"), vec![]),
        (4000, Event::Tick, second),
        (4600, echo("Alice: one"), taken_back(1, 4600)),
        (5200, Event::Tick, vec![]),
        (
            5300,
            echo("Alice: two"),
            vec![Action::RelayedToGame(Chat::Guild), gc("Alice: three")],
        ),
    ];
    check(&mut core, now, steps);
}

#[test]
fn a_line_that_both_can_be_settles_the_line_in_flight() {
    let (mut core, now) = settled_core();
    let second = gave_up_then_sent(1, "Alice: same");
    let steps = vec![
        (0, discord_with_id(1, "same"), vec![gc("Alice: same")]),
        (10, discord_with_id(2, "same"), vec![]),
        (4000, Event::Tick, second),
        (
            4100,
            echo("Alice: same"),
            vec![Action::RelayedToGame(Chat::Guild)],
        ),
        // The line in flight has its answer, so the next one is the late one's.
        (4200, echo("Alice: same"), taken_back(1, 4200)),
    ];
    check(&mut core, now, steps);
}

// Hypixel can change a text.
#[test]
fn a_line_with_another_text_settles_the_line_in_flight() {
    let (mut core, now) = settled_core();
    let second = gave_up_then_sent(1, "Alice: two");
    let steps = vec![
        (0, discord_with_id(1, "one"), vec![gc("Alice: one")]),
        (10, discord_with_id(2, "two"), vec![]),
        (4000, Event::Tick, second),
        (
            4100,
            echo("Alice: tw"),
            vec![Action::RelayedToGame(Chat::Guild)],
        ),
        (7100, Event::Tick, vec![]),
        (7200, echo("Alice: one"), taken_back(1, 7200)),
    ];
    check(&mut core, now, steps);
}

// The same text in the other chat is another line.
#[test]
fn a_line_in_the_other_chat_is_no_late_answer() {
    let (mut core, now) = settled_core();
    let steps = vec![
        (0, discord_with_id(1, "one"), vec![gc("Alice: one")]),
        (4000, Event::Tick, gave_up(1)),
        (
            4100,
            line("Officer > [VIP+] TIDEWATERRRRRRRR [GM]: Alice: one"),
            vec![],
        ),
        (4200, echo("Alice: one"), taken_back(1, 4200)),
    ];
    check(&mut core, now, steps);
}

// The bridge dropped the parts after it, so the game never got the whole message.
#[test]
fn a_late_part_before_the_last_one_keeps_the_reaction() {
    let (mut core, now) = settled_core();
    let (a, b) = ("a".repeat(240), "b".repeat(20));
    let first = format!("Alice: {a} ➩");
    let steps = vec![
        (0, discord_with_id(1, &format!("{a} {b}")), vec![gc(&first)]),
        (4000, Event::Tick, gave_up(1)),
        (4700, echo(&first), vec![answered_late(1, 4700)]),
        (5300, Event::Tick, vec![]),
    ];
    check(&mut core, now, steps);
}

// No Discord message waits for a command's answer, but its late line answers no other line.
#[test]
fn a_late_command_answer_leaves_the_line_in_flight_waiting() {
    let (mut core, now) = settled_core_with(super::starting_cores::linked_steve());
    let at = |ms| now + Duration::from_millis(ms);
    let sent = sends(core.handle(line("Guild > [VIP] Steve [Officer]: !status"), now));
    let [Action::SendInGame(answer)] = &sent[..] else {
        panic!("{sent:?}");
    };
    let text = answer.strip_prefix("gc ").unwrap();
    let post = line_card_to(GUILD_CHANNEL, said_card("TIDEWATERRRRRRRR", GRAY, &[text]));
    let answer = echo(text);
    core.handle(discord_with_id(1, "one"), at(10));
    core.handle(discord_with_id(2, "two"), at(20));
    let steps = vec![
        (
            4000,
            Event::Tick,
            vec![
                Action::LineUnanswered { kind: "gc" },
                post,
                gc("Alice: one"),
            ],
        ),
        (4100, answer, vec![]),
        (4600, Event::Tick, vec![]),
        (
            4700,
            echo("Alice: one"),
            vec![Action::RelayedToGame(Chat::Guild), gc("Alice: two")],
        ),
    ];
    check(&mut core, now, steps);
}
