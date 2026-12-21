use super::*;

#[test]
fn a_message_queued_in_an_outage_fails_after_15_seconds_and_never_goes() {
    let (mut core, now) = settled_core();
    let at = |secs| now + Duration::from_secs(secs);
    let one = NonZeroU64::new(1).unwrap();
    core.handle(Event::Disconnected(Side::Minecraft), now);
    assert_eq!(core.handle(discord_with_id(1, "one"), now), [waiting(one)]);
    assert_eq!(core.handle(Event::Tick, at(14)), []);
    assert_eq!(
        core.handle(Event::Tick, at(15)),
        [rejected(one), not_waiting(one)]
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
    assert!(actions.contains(&not_waiting(one)), "{actions:?}");
    assert!(!actions.contains(&rejected(one)), "{actions:?}");
}

const TOO_FAST: &str = "You are sending commands too fast! Please slow down.";

// Hypixel answers each line 200 ms after it went out, and the core gets a tick every 100 ms. The
// lines go a second apart, or 2 seconds apart after a refusal as too fast, so 15 or 7 of 20
// messages written at once go out in time.
#[test]
fn a_long_queue_sends_the_lines_in_time_and_drops_the_rest() {
    for (label, too_fast, in_time) in [("1 s apart", false, 15), ("2 s apart", true, 7)] {
        let (mut core, now) = settled_core();
        let at = |ms| now + Duration::from_millis(ms);
        let ids: Vec<NonZeroU64> = (1..=20).map(|id| NonZeroU64::new(id).unwrap()).collect();
        let mut events: Vec<(u64, Event)> = (ids.iter())
            .map(|id| (0, discord_with_id(id.get(), &format!("m{id}"))))
            .collect();
        events.extend((0..=20_000).step_by(100).map(|ms| (ms, Event::Tick)));
        let mut refuse = too_fast;
        let mut actions = Vec::new();
        while !events.is_empty() {
            let (ms, event) = events.remove(0);
            let handled = core.handle(event, at(ms));
            for action in &handled {
                let Action::SendInGame(text) = action else {
                    continue;
                };
                let answer = if std::mem::take(&mut refuse) {
                    line(TOO_FAST)
                } else {
                    echo(text.strip_prefix("gc ").unwrap())
                };
                let place = events.partition_point(|(due, _)| *due <= ms + 200);
                events.insert(place, (ms + 200, answer));
            }
            actions.extend(handled);
        }
        for (index, id) in ids.iter().enumerate() {
            let sent = actions.contains(&gc(&format!("Alice: m{id}")));
            let failed = actions.contains(&rejected(*id));
            let expected = (index < in_time, index >= in_time);
            assert_eq!((sent, failed), expected, "{label}: m{id}");
        }
    }
}
