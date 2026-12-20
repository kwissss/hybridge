use super::*;

#[test]
fn text_that_hypixel_blocks_or_rewrites_goes_in_a_form_it_lets_through() {
    let cases = [
        // Captured: Hypixel let "Discord" through in guild chat.
        ("join our Discord", "join our Discord"),
        ("ez", "_ez"),
        ("gg EZ!", "gg _EZ!"),
        ("ezpz win", "ezp_z win"),
        ("easy breezy", "easy breezy"),
        ("192.168.0.1", "192,168,0,1"),
        (
            "leaking for 1 074 824 100 coins",
            "leaking for 1,074,824,100 coins",
        ),
        ("call 123456789012 now", "call 123,456,789,012 now"),
        ("three 10.20.30 groups stay", "three 10.20.30 groups stay"),
        ("level 539.23", "level 539.23"),
    ];
    for (content, expected) in cases {
        let (mut core, now) = connected_core();
        assert_eq!(
            core.handle(discord("Alice", content), now),
            [gc(&format!("Alice: {expected}"))],
            "{content}"
        );
    }
}

#[test]
fn a_long_message_reaches_the_game_in_four_parts_at_most() {
    let (mut core, now) = connected_core();
    let content = "word ".repeat(400);
    let mut actions = core.handle(discord_with_id(1, content.trim()), now);
    for second in 1..=8 {
        actions.extend(core.handle(Event::Tick, now + Duration::from_secs(second)));
    }
    let sent: Vec<String> = actions
        .iter()
        .filter_map(|action| match action {
            Action::SendInGame(text) => Some(text.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(sent.len(), 4, "{sent:?}");
    assert!(sent[3].ends_with('…'), "{}", sent[3]);
    assert!(
        actions.contains(&Action::AddReaction {
            channel: GUILD_CHANNEL,
            message: NonZeroU64::new(1).unwrap(),
            emoji: ReactionEmoji::Unicode("✂️"),
        }),
        "{actions:?}"
    );
}

#[test]
fn guild_chat_turned_off_is_turned_on_again() {
    let (mut core, now) = settled_core();
    core.handle(discord("Alice", "hi"), now);
    // Captured from Hypixel after /guild toggle.
    let reply =
        "You cannot send guild chat with your guild chat disabled! Use /g toggle to enable it!";
    let actions = core.handle(line(reply), now);
    assert!(actions.contains(&rejected(MESSAGE_ID)), "{actions:?}");
    assert!(
        actions.contains(&alert(
            AlertKind::GuildChatTurnedOn,
            "Guild chat was turned off for the bridge account, so Hybridge turned it on again.",
            YELLOW
        )),
        "{actions:?}"
    );
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [Action::SendInGame("g toggle".into()), online_line()]
    );
}
