use super::*;

fn counts(actions: Vec<Action>) -> Vec<Relayed> {
    actions
        .into_iter()
        .flat_map(|action| match action {
            Action::PostEmbeds { relayed, .. } => relayed,
            _ => Vec::new(),
        })
        .collect()
}

fn to_game(actions: Vec<Action>) -> Vec<Chat> {
    actions
        .into_iter()
        .filter_map(|action| match action {
            Action::RelayedToGame(chat) => Some(chat),
            _ => None,
        })
        .collect()
}

// The game shows each line of the bridge account in chat, which tells that the line went out.
fn echo(text: &str) -> Event {
    line(&format!("Guild > [VIP+] KRISTIAAAAAAAAAN [GM]: {text}"))
}

#[test]
fn chat_lines_count_when_their_post_goes_to_discord() {
    let cases = [
        (
            "guild chat",
            "Guild > [VIP] Steve [Member]: hi",
            vec![Relayed {
                chat: Chat::Guild,
                messages: 1,
            }],
        ),
        (
            "officer chat",
            "Officer > [VIP] Steve [Officer]: hi",
            vec![Relayed {
                chat: Chat::Officer,
                messages: 1,
            }],
        ),
        ("party chat", "Party > [VIP] Steve: hi", vec![]),
        ("empty message", "Guild > [VIP] Steve [Member]: ", vec![]),
        (
            "the bridge account's own line",
            "Guild > [VIP+] KRISTIAAAAAAAAAN [GM]: hi",
            vec![],
        ),
    ];
    for (name, text, expected) in cases {
        let (mut core, now) = ready_core();
        let before = core.handle(line(text), now);
        assert_eq!(counts(before), [], "{name}: before the post");
        let posted = core.handle(Event::Tick, now + Duration::from_secs(1));
        assert_eq!(counts(posted), expected, "{name}");
    }
}

#[test]
fn a_post_counts_each_chat_line_in_it() {
    let (mut core, now) = ready_core();
    let mut actions = Vec::new();
    for text in ["one", "two", "three"] {
        actions.extend(core.handle(line(&format!("Guild > [VIP] Steve [Member]: {text}")), now));
    }
    actions.extend(core.handle(Event::Tick, now + Duration::from_secs(1)));
    assert_eq!(
        counts(actions),
        [Relayed {
            chat: Chat::Guild,
            messages: 3,
        }]
    );
}

#[test]
fn one_channel_for_both_chats_counts_each_chat() {
    let (mut core, now) = ready_core_with(Settings {
        officer_channel: Some(GUILD_CHANNEL),
        ..settings()
    });
    let mut actions = Vec::new();
    for text in [
        "Guild > [VIP] Steve [Member]: one",
        "Officer > [VIP] Steve [Officer]: two",
        "Guild > [VIP] Steve [Member]: three",
    ] {
        actions.extend(core.handle(line(text), now));
    }
    actions.extend(core.handle(Event::Tick, now + Duration::from_secs(1)));
    assert_eq!(
        counts(actions),
        [
            Relayed {
                chat: Chat::Guild,
                messages: 2,
            },
            Relayed {
                chat: Chat::Officer,
                messages: 1,
            },
        ]
    );
}

#[test]
fn bridge_answers_do_not_count() {
    let (mut core, now) = ready_core();
    let mut actions = core.handle(line("Guild > [VIP] Steve [Member]: !help"), now);
    actions.extend(core.handle(Event::Tick, now + Duration::from_secs(1)));
    let posts = actions
        .iter()
        .filter(|action| matches!(action, Action::PostEmbeds { .. }))
        .count();
    assert_eq!(posts, 2);
    assert_eq!(
        counts(actions),
        [Relayed {
            chat: Chat::Guild,
            messages: 1,
        }]
    );
}

#[test]
fn a_chat_line_without_its_bridge_channel_does_not_count() {
    let (mut core, now) = ready_core_with(Settings {
        officer_channel: None,
        ..settings()
    });
    let mut actions = core.handle(line("Officer > [VIP] Steve [Officer]: hi"), now);
    actions.extend(core.handle(Event::Tick, now + Duration::from_secs(1)));
    assert_eq!(counts(actions), []);
}

#[test]
fn discord_messages_count_when_the_game_shows_them() {
    let officer = Event::DiscordMessage(Box::new(DiscordMessage {
        channel: OFFICER_CHANNEL,
        ..message("hi")
    }));
    let cases = [
        ("guild channel", discord("Alice", "hi"), vec![Chat::Guild]),
        ("officer channel", officer, vec![Chat::Officer]),
        (
            "a Discord bot",
            Event::DiscordMessage(Box::new(DiscordMessage {
                author: DiscordUser {
                    bot: true,
                    ..user("hybridge")
                },
                ..message("hi")
            })),
            vec![],
        ),
        (
            "another channel",
            Event::DiscordMessage(Box::new(DiscordMessage {
                channel: OTHER_CHANNEL,
                ..message("hi")
            })),
            vec![],
        ),
        ("no text and nothing attached", discord("Alice", ""), vec![]),
    ];
    for (name, event, expected) in cases {
        let (mut core, now) = ready_core();
        assert_eq!(
            to_game(core.handle(event, now)),
            [],
            "{name}: before the echo"
        );
        assert_eq!(
            to_game(core.handle(echo("Alice: hi"), now)),
            expected,
            "{name}"
        );
    }
}

#[test]
fn a_message_in_parts_counts_once_with_its_last_part() {
    let (mut core, now) = ready_core();
    let a = "a".repeat(240);
    let b = "b".repeat(20);
    core.handle(discord("Alice", &format!("{a} {b}")), now);
    assert_eq!(
        to_game(core.handle(echo(&format!("Alice: {a} ➩")), now)),
        []
    );
    let later = now + Duration::from_secs(1);
    core.handle(Event::Tick, later);
    assert_eq!(
        to_game(core.handle(echo(&format!("➩{b}")), later)),
        [Chat::Guild]
    );
}

#[test]
fn a_rejected_message_does_not_count() {
    for reply in REJECTIONS {
        let (mut core, now) = ready_core();
        core.handle(discord("Alice", "hi"), now);
        assert_eq!(to_game(core.handle(line(reply), now)), [], "{reply}");
        assert_eq!(to_game(core.handle(echo("Alice: hi"), now)), [], "{reply}");
    }
}

#[test]
fn a_message_sent_before_a_disconnect_does_not_count_after_it() {
    let (mut core, now) = ready_core();
    core.handle(discord("Alice", "hi"), now);
    core.handle(Event::Disconnected(Side::Minecraft), now);
    let later = now + Duration::from_secs(5);
    core.handle(Event::Connected(Side::Minecraft), later);
    assert_eq!(to_game(core.handle(echo("Alice: hi"), later)), []);
}
