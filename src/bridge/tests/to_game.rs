use super::*;

#[test]
fn discord_message_goes_to_guild_chat() {
    let (mut core, now) = connected_core();
    assert_eq!(
        core.handle(discord("Alice", "hello there"), now),
        [gc("Alice: hello there")]
    );
}

#[test]
fn mentions_become_names() {
    let names = MentionNames {
        users: HashMap::from([(1, "Bob".into())]),
        roles: HashMap::from([(2, "Officers".into())]),
        channels: HashMap::from([(3, "general".into())]),
    };
    let cases = [
        ("user", "hi <@1>", "hi @Bob"),
        ("user with nickname form", "hi <@!1>", "hi @Bob"),
        ("role", "<@&2> look", "@Officers look"),
        ("channel", "see <#3>", "see #general"),
        ("unknown user", "hi <@9>", "hi @unknown"),
        ("unknown channel", "see <#9>", "see #unknown"),
        ("everyone stays text", "@everyone hi", "@everyone hi"),
        ("not a mention", "a <b> c <@x>", "a <b> c <@x>"),
    ];
    for (name, content, expected) in cases {
        let (mut core, now) = connected_core();
        let event = Event::DiscordMessage(Box::new(DiscordMessage {
            names: names.clone(),
            ..message(content)
        }));
        assert_eq!(
            core.handle(event, now),
            [gc(&format!("Alice: {expected}"))],
            "{name}"
        );
    }
}

#[test]
fn timestamps_and_command_mentions_become_readable() {
    let cases = [
        (
            "timestamp",
            "raid <t:1618953630>",
            "raid 2021-04-20 21:20 UTC",
        ),
        (
            "relative timestamp",
            "ends <t:1700000000:R>!",
            "ends 2023-11-14 22:13 UTC!",
        ),
        (
            "midnight on a leap day",
            "<t:1709164800:d>",
            "2024-02-29 00:00 UTC",
        ),
        ("timestamp without a number", "<t:soon:R>", "<t:soon:R>"),
        (
            "last timestamp with a year of four digits",
            "<t:253402300799>",
            "9999-12-31 23:59 UTC",
        ),
        (
            "first timestamp after the year 9999",
            "<t:253402300800>",
            "<t:253402300800>",
        ),
        (
            "timestamp past every calendar",
            "<t:18446744073709551615>",
            "<t:18446744073709551615>",
        ),
        ("command", "use </status:816437322781949972>", "use /status"),
        (
            "subcommand",
            "</foo group bar:123456789012345678> now",
            "/foo group bar now",
        ),
        ("not a command", "a </b> c </b:x>", "a </b> c </b:x>"),
    ];
    for (name, content, expected) in cases {
        let (mut core, now) = connected_core();
        assert_eq!(
            core.handle(discord("Alice", content), now),
            [gc(&format!("Alice: {expected}"))],
            "{name}"
        );
    }
}

#[test]
fn emoji_become_names() {
    let cases = [
        ("custom emoji", "nice <:pepega:123>", "nice :pepega:"),
        ("animated custom emoji", "<a:dance:456>!", ":dance:!"),
        ("unicode emoji", "hi 😄", "hi :smile:"),
        ("emoji between letters", "a😄b", "a:smile:b"),
        ("emoji presentation", "❤️ it", ":heart: it"),
        ("skin tone", "👍🏽", ":+1:"),
        (
            "joined sequence",
            "👨\u{200d}👩\u{200d}👧",
            ":family_man_woman_girl:",
        ),
        ("flag", "🇳🇱", ":netherlands:"),
        (
            "without a shortcode",
            "🫩 🫹🏽",
            ":face_with_bags_under_eyes: :leftwards_thumb_sign:",
        ),
        ("flag without a shortcode", "🇨🇶", ":flag_sark:"),
        (
            "joined sequence without a shortcode",
            "🧑\u{200d}🧑\u{200d}🧒",
            ":family_adult_adult_child:",
        ),
        (
            "symbols the game shows",
            "© ™ ♥ ✔ 1 # ⭐ ☕ ⚡",
            "© ™ ♥ ✔ 1 # ⭐ ☕ ⚡",
        ),
        (
            "captured: symbols that Hypixel drops",
            "✅ ❌ ❗ ⚽",
            ":white_check_mark: :x: :exclamation: :soccer:",
        ),
    ];
    for (name, content, expected) in cases {
        let (mut core, now) = connected_core();
        assert_eq!(
            core.handle(discord("Alice", content), now),
            [gc(&format!("Alice: {expected}"))],
            "{name}"
        );
    }
}

#[test]
fn filtered_words_are_censored_in_the_names_of_emoji() {
    let cases = [
        ("a shortcode", "🔥", ":[censored]:"),
        ("a full name", "🫩", ":face_with_[censored]_under_eyes:"),
        ("a phrase", "a 🫈", "a :[censored]:"),
    ];
    for (name, content, expected) in cases {
        let words = ["fire", "bags", "hairy creature"].map(String::from);
        let filtered = settings().with_filtered_words(words.into());
        let (mut core, now) = connected_core_with(filtered);
        assert_eq!(
            core.handle(discord("Alice", content), now),
            [
                censored(MESSAGE_ID.get(), "🤐"),
                gc(&format!("Alice: {expected}"))
            ],
            "{name}"
        );
    }
}

#[test]
fn stickers_show_their_names() {
    let cases = [
        ("sticker alone", "", vec!["Wave"], "Alice: [sticker: Wave]"),
        (
            "sticker with text",
            "look",
            vec!["Wave"],
            "Alice: look [sticker: Wave]",
        ),
        (
            "two stickers",
            "",
            vec!["Wave", "Hi 👋"],
            "Alice: [sticker: Wave] [sticker: Hi :wave:]",
        ),
        (
            "a link in a sticker's name",
            "",
            vec!["http://a.b"],
            "Alice: [sticker: [link]",
        ),
    ];
    for (name, content, stickers, expected) in cases {
        let (mut core, now) =
            connected_core_with(settings().with_link_encoder(LinkEncoder::Placeholder));
        let event = Event::DiscordMessage(Box::new(DiscordMessage {
            sticker_names: stickers.into_iter().map(String::from).collect(),
            ..message(content)
        }));
        assert_eq!(core.handle(event, now), [gc(expected)], "{name}");
    }
}

#[test]
fn forwarded_messages_start_with_a_mark() {
    let image = || Attachment {
        url: "https://cdn.discordapp.com/a/cat.png".into(),
        content_type: Some("image/png".into()),
    };
    let cases = [
        ("text", message("raid at 8"), "Alice: [forwarded] raid at 8"),
        (
            "attachment without text",
            DiscordMessage {
                attachments: vec![image()],
                ..message("")
            },
            "Alice: [forwarded] [image]",
        ),
        (
            "sticker without text",
            DiscordMessage {
                sticker_names: vec!["Wave".into()],
                ..message("")
            },
            "Alice: [forwarded] [sticker: Wave]",
        ),
        (
            "nothing that the game can show, such as a card",
            message(""),
            "Alice: [forwarded]",
        ),
    ];
    for (name, message, expected) in cases {
        let (mut core, now) =
            connected_core_with(settings().with_link_encoder(LinkEncoder::Placeholder));
        let event = Event::DiscordMessage(Box::new(DiscordMessage {
            forwarded: true,
            ..message
        }));
        assert_eq!(core.handle(event, now), [gc(expected)], "{name}");
    }
}

#[test]
fn filtered_words_are_censored_in_forwarded_text_and_sticker_names() {
    let cases = [
        (
            "forwarded text",
            DiscordMessage {
                forwarded: true,
                ..message("a bad raid")
            },
            "Alice: [forwarded] a [censored] raid",
        ),
        (
            "sticker name",
            DiscordMessage {
                sticker_names: vec!["Bad Cat".into()],
                ..message("look")
            },
            "Alice: look [sticker: [censored] Cat]",
        ),
    ];
    for (name, message, expected) in cases {
        let (mut core, now) =
            connected_core_with(settings().with_filtered_words(vec!["bad".into()]));
        assert_eq!(
            core.handle(Event::DiscordMessage(Box::new(message)), now),
            [censored(1000, "🤐"), gc(expected)],
            "{name}"
        );
    }
}

#[test]
fn replies_name_the_target() {
    let bridge_card = |text: &str| Reply {
        author: DiscordUser {
            display_name: "hybridge".into(),
            username: "hybridge".into(),
            bot: true,
        },
        user: NonZeroU64::new(8).unwrap(),
        bridge_post: Some(text.into()),
        message: MESSAGE_ID,
    };
    let cases = [
        (
            "reply to a Discord member",
            Reply {
                author: user("Bob"),
                user: NonZeroU64::new(8).unwrap(),
                bridge_post: None,
                message: MESSAGE_ID,
            },
            "Alice [to] Bob: hi",
        ),
        (
            "target name is cleaned",
            Reply {
                author: user("[Bob]"),
                user: NonZeroU64::new(8).unwrap(),
                bridge_post: None,
                message: MESSAGE_ID,
            },
            "Alice [to] Bob: hi",
        ),
        (
            "reply to a post of the bridge that is no card",
            bridge_card(""),
            "Alice: hi",
        ),
        (
            "reply to a relayed line in the card look",
            bridge_card("**Steve\\_99**"),
            "Alice [to] Steve_99: hi",
        ),
        (
            "reply to a relayed line in the card look with the player's head",
            bridge_card("<:8667ba71b85a4004af54457a9734eed7:77>\u{2002}**Steve**"),
            "Alice [to] Steve: hi",
        ),
        (
            "reply to a card whose first text holds more than a name",
            bridge_card("**Steve**\nhi all"),
            "Alice: hi",
        ),
        (
            "reply to a notice card of the bridge",
            bridge_card("**Hybridge is online.**"),
            "Alice: hi",
        ),
        (
            "reply to a card of the bridge whose title is no player name",
            bridge_card("**Microsoft login**\nOpen the link in a private browser window."),
            "Alice: hi",
        ),
        (
            "reply to another bot",
            Reply {
                author: DiscordUser {
                    display_name: "hybridge".into(),
                    username: "hybridge".into(),
                    bot: true,
                },
                user: NonZeroU64::new(8).unwrap(),
                bridge_post: None,
                message: MESSAGE_ID,
            },
            "Alice [to] hybridge: hi",
        ),
    ];
    for (name, reply, expected) in cases {
        let (mut core, now) = connected_core();
        let event = Event::DiscordMessage(Box::new(DiscordMessage {
            reply_to: Some(reply),
            ..message("hi")
        }));
        assert_eq!(core.handle(event, now), [gc(expected)], "{name}");
    }
}

#[test]
fn long_messages_split_into_parts() {
    let a = "a".repeat(240);
    let b = "b".repeat(20);
    let c = "c".repeat(300);
    let cases = [
        (
            "split at the last space that fits",
            format!("{a} {b}"),
            [format!("Alice: {a} ➩"), format!("➩{b}")],
        ),
        (
            "a word longer than a line",
            c.clone(),
            [format!("Alice: {}➩", &c[..242]), format!("➩{}", &c[242..])],
        ),
    ];
    for (name, content, [first, second]) in cases {
        let (mut core, now) = ready_core();
        let actions = core.handle(discord("Alice", &content), now);
        assert_eq!(
            echoed_parts(&mut core, actions, now),
            [gc(&first), gc(&second)],
            "{name}"
        );
    }
}

// Hypixel disconnects the bridge account for a line over 255 bytes of UTF-8.
// Pridge joins a part that ends with the marker to the next one, and shows the
// whole message at a part that starts with the marker but does not end with it.
#[test]
fn middle_parts_carry_the_marker_at_both_ends() {
    let (mut core, now) = ready_core();
    let content = "e".repeat(600);
    let actions = core.handle(discord("Alice", &content), now);
    assert_eq!(
        echoed_parts(&mut core, actions, now),
        [
            gc(&format!("Alice: {}➩", "e".repeat(242))),
            gc(&format!("➩{}➩", "e".repeat(246))),
            gc(&format!("➩{}", "e".repeat(112))),
        ]
    );
}

#[test]
fn line_budget_counts_bytes() {
    let (mut core, now) = ready_core();
    let content = "é".repeat(125);
    let actions = core.handle(discord("Alice", &content), now);
    assert_eq!(
        echoed_parts(&mut core, actions, now),
        [
            gc(&format!("Alice: {}➩", "é".repeat(121))),
            gc(&format!("➩{}", "é".repeat(4))),
        ]
    );
}

#[test]
fn a_message_that_fills_one_line_stays_whole() {
    let (mut core, now) = connected_core();
    let text = "d".repeat(245);
    let sent = core.handle(discord("Alice", &text), now);
    assert_eq!(sent, [gc(&format!("Alice: {text}"))]);
    assert_eq!(format!("gc Alice: {text}").len(), 255);
}

// A vanilla server disconnects a client whose chat command holds a section sign or a control
// character.
#[test]
fn section_signs_and_control_characters_never_reach_the_game() {
    let (mut core, now) = connected_core();
    let message = Event::DiscordMessage(Box::new(DiscordMessage {
        author: user("Al§ice\u{7f}"),
        names: MentionNames {
            users: HashMap::from([(1, "B\u{1}ob§".into())]),
            ..MentionNames::default()
        },
        ..message("§chi\u{0} <@1>\u{9b}!")
    }));
    assert_eq!(core.handle(message, now), [gc("Alice: chi @Bob!")]);
}

#[test]
fn officer_bridge_channel_goes_to_officer_chat() {
    let (mut core, now) = connected_core();
    let message = Event::DiscordMessage(Box::new(DiscordMessage {
        channel: OFFICER_CHANNEL,
        ..message("hello officers")
    }));
    assert_eq!(
        core.handle(message, now),
        [Action::SendInGame("oc Alice: hello officers".into())]
    );
}

#[test]
fn author_names_lose_separators() {
    let cases = [
        ("plain name", "Alice", "Alice"),
        ("colon", "Ali:ce", "Alice"),
        ("guillemet", "Ali»ce", "Alice"),
        ("angle bracket", "Ali>ce", "Alice"),
        ("square brackets", "[Mod] Alice", "Mod Alice"),
        ("all separators", "[a]:b»c>d", "abcd"),
        ("only separators", "[»>:]", "alice"),
        ("space left at the end", "Alice ]", "Alice"),
        ("only spaces left", "[ ]", "alice"),
    ];
    for (name, author, expected) in cases {
        let (mut core, now) = connected_core();
        assert_eq!(
            core.handle(discord(author, "hi"), now),
            [gc(&format!("{expected}: hi"))],
            "{name}"
        );
    }
}

// Hypixel drops an emoji from chat, so a name of only emoji would leave the line without one.
#[test]
fn author_and_reply_names_lose_the_emoji_that_the_game_does_not_show() {
    let cases = [
        ("only emoji", "🔥🔥", "alex_99"),
        ("emoji with spaces and separators", "[🔥] 👨‍👩‍👧 ✨", "alex_99"),
        (
            "joined emoji without a name of their own",
            "🐱\u{200d}👤",
            "alex_99",
        ),
        (
            "a joined emoji in its emoji form",
            "🐱\u{fe0f}\u{200d}👤",
            "alex_99",
        ),
        ("a skin tone on an emoji that takes none", "🐱🏽", "alex_99"),
        (
            "a flag of a region that is no emoji",
            "🏴\u{e0075}\u{e0073}\u{e0074}\u{e0078}\u{e007f}",
            "alex_99",
        ),
        ("emoji around a name", "🔥 Alex 🔥", "Alex"),
        ("an emoji inside a name", "Sir 🔥 Alex", "Sir Alex"),
        ("symbols that the game shows", "♥ Alex ⭐", "♥ Alex ⭐"),
        ("only a symbol that the game shows", "♥", "♥"),
    ];
    for (name, display_name, expected) in cases {
        let member = || DiscordUser {
            username: "alex_99".into(),
            ..user(display_name)
        };
        let reply = Reply {
            author: member(),
            user: NonZeroU64::new(8).unwrap(),
            bridge_post: None,
            message: MESSAGE_ID,
        };
        let (mut core, now) = connected_core();
        let event = Event::DiscordMessage(Box::new(DiscordMessage {
            author: member(),
            reply_to: Some(reply),
            ..message("hi")
        }));
        assert_eq!(
            core.handle(event, now),
            [gc(&format!("{expected} [to] {expected}: hi"))],
            "{name}"
        );
    }
}

#[test]
fn line_breaks_become_spaces() {
    let (mut core, now) = connected_core();
    assert_eq!(
        core.handle(discord("Alice", "one\ntwo\r\nthree"), now),
        [gc("Alice: one two three")]
    );
}

#[test]
fn discord_messages_that_stay_on_discord() {
    let other_channel = NonZeroU64::new(7).unwrap();
    let cases = [
        (
            "a Discord bot, such as the bridge's own posts",
            Event::DiscordMessage(Box::new(DiscordMessage {
                author: DiscordUser {
                    display_name: "hybridge".into(),
                    username: "hybridge".into(),
                    bot: true,
                },
                ..message("**Steve**: hi")
            })),
        ),
        (
            "another channel",
            Event::DiscordMessage(Box::new(DiscordMessage {
                channel: other_channel,
                ..message("hi")
            })),
        ),
        ("no text and nothing attached", discord("Alice", "")),
        ("only spaces", discord("Alice", "  ")),
    ];
    for (name, event) in cases {
        let (mut core, now) = connected_core();
        assert_eq!(core.handle(event, now), [], "{name}");
    }
}

#[test]
fn a_voice_message_shows_as_a_label_with_its_length() {
    let voice = |length| DiscordMessage {
        voice_message: Some(VoiceMessage { length }),
        ..message("")
    };
    let seconds = |seconds| Some(Duration::from_secs(seconds));
    for encoder in [LinkEncoder::Pridge, LinkEncoder::Placeholder] {
        let cases = [
            (
                "12 seconds",
                voice(seconds(12)),
                "Alice: [voice message 12s]",
            ),
            (
                "a part of a second rounds up",
                voice(Some(Duration::from_millis(11_040))),
                "Alice: [voice message 12s]",
            ),
            (
                "forwarded",
                DiscordMessage {
                    forwarded: true,
                    ..voice(seconds(65))
                },
                "Alice: [forwarded] [voice message 1m 5s]",
            ),
            (
                "as a reply",
                DiscordMessage {
                    reply_to: Some(Reply {
                        author: user("Bob"),
                        user: NonZeroU64::new(8).unwrap(),
                        bridge_post: None,
                        message: MESSAGE_ID,
                    }),
                    ..voice(seconds(12))
                },
                "Alice [to] Bob: [voice message 12s]",
            ),
            ("without a length", voice(None), "Alice: [voice message]"),
        ];
        for (name, message, expected) in cases {
            let (mut core, now) = connected_core_with(settings().with_link_encoder(encoder));
            assert_eq!(
                core.handle(Event::DiscordMessage(Box::new(message)), now),
                [gc(expected)],
                "{name}, {encoder:?}"
            );
        }
    }
}
