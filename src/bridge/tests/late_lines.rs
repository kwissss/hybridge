use super::lost_replies::{TOO_OLD, lost_reply};
use super::*;

#[test]
fn a_message_queued_in_an_outage_fails_after_15_seconds_and_never_goes() {
    let (mut core, now) = settled_core();
    let at = |secs| now + Duration::from_secs(secs);
    let one = NonZeroU64::new(1).unwrap();
    core.handle(Event::Disconnected(Side::Minecraft), now);
    assert_eq!(core.handle(discord_with_id(1, "one"), now), []);
    assert_eq!(core.handle(Event::Tick, at(14)), []);
    assert_eq!(
        core.handle(Event::Tick, at(15)),
        [
            rejected(one),
            lost(one, LostReason::TooOld),
            lost_reply(1, TOO_OLD)
        ]
    );
    let back = core.handle(Event::Connected(Side::Minecraft), at(16));
    let sent = sends_over_time(&mut core, back, at(16));
    assert!(!sent.contains(&gc("Alice: one")), "{sent:?}");
}

#[test]
fn a_message_that_goes_out_within_15_seconds_is_sent() {
    let (mut core, now) = settled_core();
    let at = |secs| now + Duration::from_secs(secs);
    let one = NonZeroU64::new(1).unwrap();
    core.handle(Event::Disconnected(Side::Minecraft), now);
    core.handle(discord_with_id(1, "one"), now);
    let mut actions = core.handle(Event::Connected(Side::Minecraft), at(5));
    for secs in 6..=20 {
        let tick = core.handle(Event::Tick, at(secs));
        actions.extend(echoed(&mut core, tick, at(secs)));
    }
    assert!(actions.contains(&gc("Alice: one")), "{actions:?}");
    assert!(!actions.contains(&rejected(one)), "{actions:?}");
}

// Hypixel answers a line 200 ms after it went out at `ms`, after the events due by then.
fn answer_later(events: &mut Vec<(u64, Event)>, ms: u64, answer: Event) {
    let place = events.partition_point(|(due, _)| *due <= ms + 200);
    events.insert(place, (ms + 200, answer));
}

// Hypixel answers each line 200 ms after it went out, and the core gets a tick every 100 ms. The
// lines go half a second apart, so 30 of 40 messages written at once go out in time.
#[test]
fn a_long_queue_sends_the_lines_in_time_and_drops_the_rest() {
    let (mut core, now) = settled_core();
    let at = |ms| now + Duration::from_millis(ms);
    let ids: Vec<NonZeroU64> = (1..=40).map(|id| NonZeroU64::new(id).unwrap()).collect();
    let mut events: Vec<(u64, Event)> = (ids.iter())
        .map(|id| (0, discord_with_id(id.get(), &format!("m{id}"))))
        .collect();
    events.extend((0..=20_000).step_by(100).map(|ms| (ms, Event::Tick)));
    let mut actions = Vec::new();
    while !events.is_empty() {
        let (ms, event) = events.remove(0);
        let handled = core.handle(event, at(ms));
        for action in &handled {
            let Action::SendInGame(text) = action else {
                continue;
            };
            answer_later(&mut events, ms, echo(text.strip_prefix("gc ").unwrap()));
        }
        actions.extend(handled);
    }
    for (index, id) in ids.iter().enumerate() {
        let sent = actions.contains(&gc(&format!("Alice: m{id}")));
        let failed = actions.contains(&rejected(*id));
        assert_eq!((sent, failed), (index < 30, index >= 30), "m{id}");
    }
}

// The online line after `g toggle` shows whether the account can speak, and no person waits for
// it, so it goes however long it waited behind the messages.
#[test]
fn the_online_line_goes_however_long_it_waited() {
    let (mut core, now) = settled_core();
    let at = |ms| now + Duration::from_millis(ms);
    let mut events: Vec<(u64, Event)> = (1..=20)
        .map(|id| (0, discord_with_id(id, &format!("m{id}"))))
        .collect();
    events.extend((0..=30_000).step_by(100).map(|ms| (ms, Event::Tick)));
    let mut refuse = true;
    let mut sent = Vec::new();
    while !events.is_empty() {
        let (ms, event) = events.remove(0);
        for action in core.handle(event, at(ms)) {
            let Action::SendInGame(text) = action else {
                continue;
            };
            if let Some(chat) = text.strip_prefix("gc ") {
                let answer = if std::mem::take(&mut refuse) {
                    line("You cannot send guild chat with your guild chat disabled!")
                } else {
                    echo(chat)
                };
                answer_later(&mut events, ms, answer);
            }
            sent.push(text);
        }
    }
    assert_eq!(
        sent[sent.len() - 2..],
        ["g toggle", "gc Bridge is online."],
        "{sent:?}"
    );
}

// The reply goes out 14.5 seconds after the command, and Hypixel calls it a repeat. The marked
// reply would go 15 seconds after the command, too late.
#[test]
fn a_reply_that_goes_again_as_a_repeat_keeps_its_age() {
    let (mut core, now) = settled_core_with(knows_steve());
    let at = |ms| now + Duration::from_millis(ms);
    let mut events: Vec<(u64, Event)> = (1..=29)
        .map(|id| (0, discord_with_id(id, &format!("m{id}"))))
        .collect();
    events.push((0, line("Guild > [VIP] Steve [Member]: !status")));
    events.extend((0..=20_000).step_by(100).map(|ms| (ms, Event::Tick)));
    let is_reply = |text: &str| text.starts_with("gc Hypixel connected");
    let mut replies = Vec::new();
    while !events.is_empty() {
        let (ms, event) = events.remove(0);
        for action in core.handle(event, at(ms)) {
            let Action::SendInGame(text) = action else {
                continue;
            };
            let answer = if is_reply(&text) {
                replies.push(ms);
                line(REPEAT)
            } else {
                echo(text.strip_prefix("gc ").unwrap())
            };
            answer_later(&mut events, ms, answer);
        }
    }
    assert_eq!(replies, [14_500]);
}
