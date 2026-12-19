use super::*;

// A line that goes in the event that queued it needs no mark.
#[test]
fn a_waiting_discord_message_names_the_event_that_queued_it() {
    let (mut core, now) = connected_core();
    let at = |ms| now + Duration::from_millis(ms);
    let two = NonZeroU64::new(2).unwrap();
    assert_eq!(
        core.handle(discord_with_id(1, "one"), at(0)),
        [gc("Alice: one")]
    );
    core.handle(discord_with_id(2, "two"), at(10));
    assert_eq!(
        core.handle(Event::Tick, at(1000)),
        [gc("Alice: two"), from_queue(at(10)), not_waiting(two)]
    );
}

#[test]
fn the_lines_after_a_login_name_the_login() {
    let mut core = core_from(settings());
    let start = Instant::now();
    let at = |seconds| start + Duration::from_secs(seconds);
    assert_eq!(
        without_alerts(core.handle(Event::Connected(Side::Minecraft), at(0))),
        [limbo()]
    );
    assert_eq!(
        core.handle(Event::Tick, at(1)),
        [online_line(), from_queue(at(0))]
    );
    assert_eq!(
        core.handle(Event::Tick, at(2)),
        [Action::SendInGame("g members".into()), from_queue(at(0))]
    );
}
