use super::*;

// The ID of a message that Discord made this many seconds after the wall clock of settings().
fn made_at(seconds: u64) -> NonZeroU64 {
    NonZeroU64::new(((1_700_000_000 + seconds - 1_420_070_400) * 1000) << 22).unwrap()
}

fn newest(message: NonZeroU64, text: Option<&str>) -> Event {
    Event::NewestMessage {
        channel: GUILD_CHANNEL,
        newest: Some(NewestMessage {
            message,
            text: text.map(Into::into),
        }),
    }
}

// A core that is ready, with the time of the wall clock of settings().
fn core_at_start() -> (Core, Instant) {
    let (core, now) = ready_core();
    (core, now - Duration::from_secs(2))
}

fn offline_line() -> String {
    notice_line(0, "⚫\u{2002}Bridge is offline.")
}

fn online_line_at(seconds: u64) -> String {
    notice_line(seconds, "🟢\u{2002}Bridge is online.")
}

#[test]
fn the_online_notice_goes_into_the_message_of_the_last_down_notice() {
    let reconnecting = notice_line(0, "The bridge is reconnecting.");
    for down in [offline_line(), reconnecting] {
        let (mut core, now) = core_at_start();
        let message = made_at(0);
        assert_eq!(
            without_saves(core.handle(
                newest(message, Some(&down)),
                now + Duration::from_secs(3599)
            )),
            [Action::EditMessage {
                message: MessageRef {
                    channel: GUILD_CHANNEL,
                    message,
                },
                card: notice_card(&[down, online_line_at(3599)]),
                enabled: true,
            }]
        );
    }
}

#[test]
fn the_online_notice_is_a_new_post_after_any_other_message() {
    let both = format!("{}\n{}", offline_line(), online_line_at(5));
    let cases = [
        ("a person's message", made_at(0), None),
        (
            "a login notice",
            made_at(0),
            Some("-# <t:1:t> **Steve** left."),
        ),
        (
            "a chat card",
            made_at(0),
            Some("**Steve**\nBridge is offline."),
        ),
        ("a chat line", made_at(0), Some("Steve: Bridge is offline.")),
        ("a notice with its online line", made_at(0), Some(&*both)),
    ];
    let posted = |seconds| {
        [card_to(
            GUILD_CHANNEL,
            notice_card(&[online_line_at(seconds)]),
        )]
    };
    for (name, message, text) in cases {
        let (mut core, now) = core_at_start();
        let event = newest(message, text);
        let at = now + Duration::from_secs(10);
        assert_eq!(core.handle(event, at), posted(10), "{name}");
    }
    let (mut core, now) = core_at_start();
    let old = newest(made_at(0), Some(&offline_line()));
    let at = now + Duration::from_secs(3600);
    assert_eq!(
        without_saves(core.handle(old, at)),
        posted(3600),
        "an hour later"
    );
}

#[test]
fn a_connection_lost_during_the_read_leaves_only_the_offline_notice() {
    let (mut core, now) = core_at_start();
    let lost = core.handle(
        Event::Disconnected(Side::Minecraft),
        now + Duration::from_secs(2),
    );
    assert!(lost.contains(&offline(2)), "{lost:?}");
    assert_eq!(
        core.handle(
            newest(made_at(2), Some(&offline_line())),
            now + Duration::from_secs(2)
        ),
        []
    );
}
