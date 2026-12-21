use super::boop::slash_boop;
use super::moderation::officer_slash;
use super::*;

fn sent(kind: &'static str, queued: Option<Instant>) -> Option<SentLine> {
    Some(SentLine { kind, queued })
}

// A line that goes in the event that queued it names no earlier event.
#[test]
fn a_waiting_discord_message_names_the_event_that_queued_it() {
    let (mut core, now) = ready_core();
    let at = |ms| now + Duration::from_millis(ms);
    let two = NonZeroU64::new(2).unwrap();
    let (actions, note) = core.handle_traced(discord_with_id(1, "one"), at(0));
    assert_eq!(actions, [gc("Alice: one")]);
    assert_eq!(note.sent, sent("gc", None));
    core.handle(discord_with_id(2, "two"), at(10));
    core.handle(echo("Alice: one"), at(500));
    let (actions, note) = core.handle_traced(Event::Tick, at(1000));
    assert_eq!(actions, [gc("Alice: two"), not_waiting(two)]);
    assert_eq!(note.sent, sent("gc", Some(at(10))));
}

#[test]
fn the_lines_after_a_login_name_the_login() {
    let mut core = core_from(settings());
    let start = Instant::now();
    let at = |seconds| start + Duration::from_secs(seconds);
    let (actions, note) = core.handle_traced(Event::Connected(Side::Minecraft), at(0));
    assert_eq!(without_saves(without_alerts(actions)), [limbo()]);
    assert_eq!(note.sent, sent("limbo", None));
    let (actions, note) = core.handle_traced(Event::Tick, at(1));
    assert_eq!(actions, [online_line()]);
    assert_eq!(note.sent, sent("gc", Some(at(0))));
    core.handle(line("You cannot say the same message twice!"), at(1));
    let (actions, note) = core.handle_traced(Event::Tick, at(2));
    assert_eq!(actions, [Action::SendInGame("g members".into())]);
    assert_eq!(note.sent, sent("g members", Some(at(0))));
}

// The kind comes from what the core queued, so the line's text never decides it.
fn sent_kind(start: (Core, Instant), event: Event) -> Option<&'static str> {
    let (mut core, now) = start;
    let (actions, note) = core.handle_traced(event, now);
    assert_eq!(sends(actions).len(), 1);
    note.sent.map(|sent| sent.kind)
}

#[test]
fn a_send_names_what_its_line_is() {
    let officer_chat = Event::DiscordMessage(Box::new(DiscordMessage {
        channel: OFFICER_CHANNEL,
        ..message("hello officers")
    }));
    assert_eq!(sent_kind(connected_core(), officer_chat), Some("oc"));
    let online = slash("online", 7, "t1");
    assert_eq!(sent_kind(settled_core(), online), Some("g online"));
    assert_eq!(sent_kind(settled_core(), slash_boop("alex")), Some("boop"));
    let ranked = ranked_core_with((settings(), ranked_kept()));
    let mute = officer_slash("mute", &["Steve", "1h"], "t1");
    assert_eq!(sent_kind(ranked, mute), Some("g mute"));
}

#[test]
fn an_event_that_sends_nothing_names_no_line() {
    let (mut core, now) = settled_core();
    let (_, note) = core.handle_traced(Event::Tick, now);
    assert_eq!(note.sent, None);
}
