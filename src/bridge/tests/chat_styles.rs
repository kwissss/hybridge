use super::*;

const VIP_GREEN: u32 = 0x55FF55;
const POST: NonZeroU64 = NonZeroU64::new(900).unwrap();

// "[VIP] Steve" in Hypixel's colors: the rank in green from the start of "[VIP]".
fn steve_says(text: &str) -> Event {
    let line = format!("Guild > [VIP] Steve [Member]: {text}");
    let rank = line.find('[').unwrap();
    Event::ChatLine(ChatText {
        text: line,
        colors: vec![(0, 0x00AA00), (rank, VIP_GREEN)],
    })
}

fn styled(style: ChatStyle) -> Core {
    core_from((settings().with_chat_style(style), steve_known()))
}

// The player directory knows Steve, so a reply to his post finds his name by UUID.
fn steve_known() -> Kept {
    seen_members(&[(STEVE, "Steve", 1_600_000_000)])
}

const HEAD: &str = "https://nmsr.nickac.dev/face/Steve?width=128";

fn lines_card(text: &str) -> Card {
    Card {
        footnote: None,
        spaced: false,
        color: VIP_GREEN,
        head: None,
        sections: vec![text.into()],
        buttons: Vec::new(),
    }
}

// A card post: the name, the lines, and the time, apart as an embed's lines are.
pub(super) fn spaced_card(name: &str, text: &str) -> Card {
    Card {
        spaced: true,
        sections: vec![name.into(), text.into(), "-# <t:1700000000:t>".into()],
        ..lines_card("")
    }
}

fn steve() -> AsPlayer {
    AsPlayer {
        name: "Steve".into(),
        avatar: HEAD.into(),
    }
}

fn styled_lines(style: ChatStyle, text: &str) -> RelayedLines {
    match style {
        ChatStyle::Embed => RelayedLines::Embeds(vec![ChatEmbed {
            name: "Steve".into(),
            head: HEAD.into(),
            color: VIP_GREEN,
            text: text.into(),
        }]),
        ChatStyle::Card => RelayedLines::Card(spaced_card("**Steve**", text)),
        ChatStyle::HeadCard => RelayedLines::Card(Card {
            head: Some(CardHead::Thumbnail(STEVE)),
            ..spaced_card("**Steve**", text)
        }),
        ChatStyle::PlayerCard => RelayedLines::PlayerCard {
            player: steve(),
            card: lines_card(text),
        },
        ChatStyle::Player => RelayedLines::Player {
            player: steve(),
            text: text.into(),
        },
    }
}

fn relayed(messages: u32) -> Vec<Relayed> {
    vec![Relayed {
        chat: Chat::Guild,
        messages,
    }]
}

// Captured on 2026-12-19, with a made-up message: Hypixel's warning after a message that mentions
// Discord comes in the same line, after a line break. A player cannot type a line break.
#[test]
fn hypixels_warning_after_a_message_is_not_relayed() {
    let mut core = styled(ChatStyle::Card);
    let said = steve_says(
        "come to our discord\nPlease be mindful of Discord links in chat as they may pose a security risk",
    );
    assert_eq!(
        relay(&mut core, said),
        [expected_post(ChatStyle::Card, "come to our discord", 1)]
    );
}

// The embed and card styles need no message ID, because a reply reads the player from the post.
fn expected_post(style: ChatStyle, text: &str, messages: u32) -> Action {
    let post = ChatPost {
        channel: GUILD_CHANNEL,
        lines: styled_lines(style, text),
        relayed: relayed(messages),
    };
    match style {
        ChatStyle::Embed | ChatStyle::Card | ChatStyle::HeadCard => Action::PostChat(post),
        _ => untagged_post(Post::Chat(post)),
    }
}

const STYLES: [ChatStyle; 5] = [
    ChatStyle::Embed,
    ChatStyle::Card,
    ChatStyle::HeadCard,
    ChatStyle::PlayerCard,
    ChatStyle::Player,
];

#[test]
fn each_style_shows_the_name_without_the_rank_and_the_rank_color() {
    for style in STYLES {
        let mut core = styled(style);
        assert_eq!(
            untagged(relay(&mut core, steve_says("hi all"))),
            [expected_post(style, "hi all", 1)],
            "{style:?}"
        );
    }
}

#[test]
fn the_embed_style_is_the_default() {
    let mut core = core_from((settings(), steve_known()));
    assert_eq!(
        relay(&mut core, steve_says("hi all")),
        [expected_post(ChatStyle::Embed, "hi all", 1)]
    );
}

#[test]
fn lines_of_one_player_join_one_post_in_each_style() {
    for style in STYLES {
        let mut core = styled(style);
        let now = Instant::now();
        core.handle(steve_says("hi all"), now);
        core.handle(steve_says("how are you"), now + Duration::from_millis(300));
        let posted = core.handle(Event::Tick, now + Duration::from_secs(1));
        assert_eq!(
            untagged(without_last_seen(posted)),
            [expected_post(style, "hi all\nhow are you", 2)],
            "{style:?}"
        );
    }
}

// Discord allows 4000 characters of text in a card. The head card style has no head emoji in
// its text, so "**Steve**", 3971 characters of lines, and room for the time fill one card.
#[test]
fn a_head_card_holds_4000_characters_of_text() {
    let mut core = styled(ChatStyle::HeadCard);
    let now = Instant::now();
    let mut lines = vec!["a".repeat(99); 39];
    lines.push("b".repeat(71));
    let mut actions = Vec::new();
    for text in lines.iter().chain([&"c".to_string()]) {
        actions.extend(core.handle(steve_says(text), now));
    }
    actions.extend(core.handle(Event::Tick, now + Duration::from_secs(1)));
    let full = lines.join("\n");
    assert_eq!(full.chars().count(), 3971);
    assert_eq!(
        without_last_seen(actions),
        [
            expected_post(ChatStyle::HeadCard, &full, 40),
            expected_post(ChatStyle::HeadCard, "c", 1),
        ]
    );
}

// A webhook posts as the player, so the bridge finds the player of a reply to it by the message
// ID of the post. The bot's embed and card name the player themselves.
#[test]
fn a_reply_to_a_relayed_line_names_the_player_in_each_style() {
    let bot = || DiscordUser {
        display_name: "Hybridge".into(),
        username: "hybridge".into(),
        bot: true,
    };
    let webhook = || DiscordUser {
        display_name: "Steve".into(),
        username: "Steve".into(),
        bot: true,
    };
    let cases = [
        (
            ChatStyle::Embed,
            Reply {
                author: bot(),
                bridge_post: Some(BridgePost::Embeds(vec![PostedEmbed {
                    author: "Steve".into(),
                    icon_url: Some(HEAD.into()),
                }])),
                message: POST,
            },
        ),
        (
            ChatStyle::Card,
            Reply {
                author: bot(),
                bridge_post: Some(BridgePost::Card("**Steve**".into())),
                message: POST,
            },
        ),
        (
            ChatStyle::HeadCard,
            Reply {
                author: bot(),
                bridge_post: Some(BridgePost::Card("**Steve**".into())),
                message: POST,
            },
        ),
        (
            ChatStyle::PlayerCard,
            Reply {
                author: webhook(),
                bridge_post: None,
                message: POST,
            },
        ),
        (
            ChatStyle::Player,
            Reply {
                author: webhook(),
                bridge_post: None,
                message: POST,
            },
        ),
    ];
    for (style, reply) in cases {
        let (mut core, now) =
            connected_core_with((settings().with_chat_style(style), steve_known()));
        let actions = relay(&mut core, steve_says("hi all"));
        if matches!(style, ChatStyle::PlayerCard | ChatStyle::Player) {
            let message = MessageRef {
                channel: GUILD_CHANNEL,
                message: POST,
            };
            core.handle(posted(&actions, Some(message)), now);
        }
        let event = Event::DiscordMessage(Box::new(DiscordMessage {
            reply_to: Some(reply),
            ..message("hello")
        }));
        assert_eq!(
            sends(core.handle(event, now)),
            [gc("Alice [to] Steve: hello")],
            "{style:?}"
        );
    }
}

// The bridge forgets the message IDs of posts on a restart and after 1000 newer posts.
#[test]
fn a_reply_to_a_card_from_before_a_restart_names_the_player() {
    let (mut core, now) =
        connected_core_with((settings().with_chat_style(ChatStyle::Card), steve_known()));
    let event = Event::DiscordMessage(Box::new(DiscordMessage {
        reply_to: Some(Reply {
            author: DiscordUser {
                display_name: "Hybridge".into(),
                username: "hybridge".into(),
                bot: true,
            },
            bridge_post: Some(BridgePost::Card("**Steve**\nhi all".into())),
            message: POST,
        }),
        ..message("hello")
    }));
    assert_eq!(
        sends(core.handle(event, now)),
        [gc("Alice [to] Steve: hello")]
    );
}

const NO_WEBHOOK: &str = "Hybridge needs the Manage Webhooks permission in <#42> to post chat lines as the player, so it posts them as embeds for now. Give the bot Manage Webhooks in that channel, or pick another chat style on the Messages page of /config.";

#[test]
fn without_manage_webhooks_the_player_styles_post_embeds_and_alert_once() {
    for style in [ChatStyle::PlayerCard, ChatStyle::Player] {
        let mut core = styled(style);
        let now = Instant::now();
        let first = relay(&mut core, steve_says("hi all"));
        let refused = Event::WebhookRefused(tag_of(&first));
        assert_eq!(
            core.handle(refused, now + Duration::from_secs(2)),
            [
                expected_post(ChatStyle::Embed, "hi all", 1),
                alert(NO_WEBHOOK, RED),
            ],
            "{style:?}"
        );
        let later = now + Duration::from_secs(10);
        core.handle(steve_says("anyone?"), later);
        let posted = core.handle(Event::Tick, later + Duration::from_secs(1));
        assert_eq!(
            without_last_seen(posted),
            [expected_post(ChatStyle::Embed, "anyone?", 1)],
            "{style:?}"
        );
    }
}

#[test]
fn a_name_that_discord_refuses_for_a_webhook_posts_an_embed() {
    let mut core = core_from(settings().with_chat_style(ChatStyle::Player));
    let actions = relay(&mut core, line("Guild > DiscordFan [Member]: hi"));
    assert_eq!(
        actions,
        [Action::PostChat(ChatPost {
            channel: GUILD_CHANNEL,
            lines: RelayedLines::Embeds(vec![ChatEmbed {
                name: "DiscordFan".into(),
                head: "https://nmsr.nickac.dev/face/DiscordFan?width=128".into(),
                color: GRAY,
                text: "hi".into(),
            }]),
            relayed: relayed(1),
        })]
    );
}

#[test]
fn the_relay_page_picks_the_chat_style() {
    let (mut core, now) = ready_core_with((settings(), steve_known()));
    super::panel::open(&mut core, now);
    let actions = core.handle(
        super::panel::click("set:relay.chat_style", &["player"], "b1"),
        now,
    );
    assert_eq!(
        super::setting_entries::audits(&actions),
        ["Chat style · Chat › Messages\n**Before:** embed\n**After:** text as the player"]
    );
    assert_eq!(
        untagged(relay(&mut core, steve_says("hi all"))),
        [expected_post(ChatStyle::Player, "hi all", 1)]
    );
}

fn manage_webhooks(granted: bool) -> Event {
    bot_access(BotAccess {
        manage_roles: true,
        manage_nicknames: true,
        webhooks: [(GUILD_CHANNEL, granted)].into(),
        ..BotAccess::default()
    })
}

#[test]
fn without_manage_webhooks_the_player_styles_post_embeds_until_the_bot_gets_it() {
    let mut core = styled(ChatStyle::Player);
    let now = Instant::now();
    let first = relay(&mut core, steve_says("hi all"));
    core.handle(Event::WebhookRefused(tag_of(&first)), now);
    core.handle(manage_webhooks(false), now);
    let opened = core.handle(
        super::panel::input("open:messages", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    let page = super::panel::text(super::panel::panel_of(&opened));
    assert!(page.starts_with("## Messages\n"), "{page}");
    assert!(
        page.contains("> ⚠️ **The chat style is off** until the bot has Manage Webhooks in <#42>."),
        "{page}"
    );
    core.handle(manage_webhooks(true), now);
    assert_eq!(
        untagged(relay(&mut core, steve_says("anyone?"))),
        [expected_post(ChatStyle::Player, "anyone?", 1)]
    );
}

// Each style shows the game text as Discord markdown, so `said` must show as `shown`.
fn shows_in_each_style(said: &str, shown: &str) {
    for style in STYLES {
        let mut core = styled(style);
        assert_eq!(
            untagged(relay(&mut core, steve_says(said))),
            [expected_post(style, shown, 1)],
            "{style:?}: {said}"
        );
    }
}

#[test]
fn bold_italics_underline_strikethrough_and_spoilers_pass_through() {
    let said = "**bold** *italics* _italics_ __underline__ ~~gone~~ ||secret||";
    shows_in_each_style(said, said);
}

#[test]
fn a_heading_shows_as_text() {
    shows_in_each_style("# BIG", "\\# BIG");
    shows_in_each_style("## Big", "\\## Big");
    shows_in_each_style("### big", "\\### big");
}

#[test]
fn subtext_shows_as_text() {
    shows_in_each_style("-# small", "\\-# small");
}

#[test]
fn a_block_quote_shows_as_text() {
    shows_in_each_style("> quoted", "\\> quoted");
    shows_in_each_style(">>> all quoted", "\\>>> all quoted");
}

#[test]
fn a_masked_link_shows_its_text_and_url() {
    shows_in_each_style(
        "see [free gems](https://example.com)",
        "see \\[free gems](https://example.com)",
    );
}

#[test]
fn discord_tokens_show_as_text() {
    let cases = [
        ("at <t:0:R>", "at \\<t:0:R>"),
        ("hi <@123>", "hi \\<@123>"),
        ("hi <@&456>", "hi \\<@&456>"),
        ("go to <#789>", "go to \\<#789>"),
        ("nice <:pog:111>", "nice \\<:pog:111>"),
        ("nice <a:dance:222>", "nice \\<a:dance:222>"),
    ];
    for (said, shown) in cases {
        shows_in_each_style(said, shown);
    }
}

// Without this, a backslash before `<` or `[` would itself be escaped by the one the bridge adds.
#[test]
fn a_backslash_shows_as_text() {
    shows_in_each_style("\\<t:0:R>", "\\\\\\<t:0:R>");
}
