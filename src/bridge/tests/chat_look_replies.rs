use super::*;

const POST: NonZeroU64 = NonZeroU64::new(900).unwrap();
const HEAD: &str = "https://nmsr.nickac.dev/face/Steve?width=128";
const AQUA: u32 = 0x55FFFF;

// The captured shape "Guild > [MVP+] Steve [SWEAT]: hi", with the rank in aqua.
fn steve_says(text: &str) -> Event {
    Event::ChatLine(ChatText {
        text: format!("Guild > [MVP+] Steve [SWEAT]: {text}"),
        colors: vec![(0, 0x00AA00), (8, AQUA)],
    })
}

// Both ranks show, so a reply must read the name from between them.
fn ranked(chat_look: ChatLook) -> Settings {
    settings()
        .with_chat_look(chat_look)
        .with_chat_hypixel_rank(true)
        .with_chat_guild_rank(true)
        .with_chat_time(true)
}

fn steve_known() -> Kept {
    seen_members(&[(STEVE, "Steve", 1_600_000_000)])
}

fn bot() -> DiscordUser {
    DiscordUser {
        display_name: "Hybridge".into(),
        username: "hybridge".into(),
        bot: true,
    }
}

fn webhook() -> DiscordUser {
    DiscordUser {
        display_name: "[MVP+] Steve [SWEAT]".into(),
        username: "[MVP+] Steve [SWEAT]".into(),
        bot: true,
    }
}

fn reply_to(reply: Reply) -> Event {
    Event::DiscordMessage(Box::new(DiscordMessage {
        reply_to: Some(reply),
        ..message("hello")
    }))
}

fn embed_post(icon_url: Option<&str>) -> Reply {
    Reply {
        author: bot(),
        bridge_post: Some(BridgePost::Embeds(vec![PostedEmbed {
            author: "[MVP+] Steve".into(),
            icon_url: icon_url.map(String::from),
        }])),
        message: POST,
    }
}

// A webhook posts as the player, so the bridge finds the player of a reply to it by the message
// ID of the post. The bot's embed and card name the player themselves.
#[test]
fn a_reply_to_a_relayed_line_names_the_player_in_each_look() {
    let card = |first: &str| Reply {
        author: bot(),
        bridge_post: Some(BridgePost::Card(first.into())),
        message: POST,
    };
    let cases = [
        (ChatLook::Card, card("**[MVP+] Steve**")),
        (
            ChatLook::Card,
            card(&format!("<:{STEVE}:77>\u{2002}**[MVP+] Steve**")),
        ),
        (ChatLook::Embed, embed_post(Some(HEAD))),
        (ChatLook::Embed, embed_post(None)),
        (
            ChatLook::AsPlayer,
            Reply {
                author: webhook(),
                bridge_post: None,
                message: POST,
            },
        ),
    ];
    for (chat_look, reply) in cases {
        let (mut core, now) = connected_core_with((ranked(chat_look), steve_known()));
        let actions = relay(&mut core, steve_says("hi all"));
        if chat_look == ChatLook::AsPlayer {
            let message = MessageRef {
                channel: GUILD_CHANNEL,
                message: POST,
            };
            core.handle(posted(&actions, Some(message)), now);
        }
        assert_eq!(
            sends(core.handle(reply_to(reply), now)),
            [gc("Alice [to] Steve: hello")],
            "{chat_look:?}"
        );
    }
}

// The bridge forgets the message IDs of posts on a restart and after 1000 newer posts.
#[test]
fn a_reply_to_a_post_from_before_a_restart_names_the_player() {
    let cases = [
        (
            ChatLook::Card,
            Reply {
                author: bot(),
                bridge_post: Some(BridgePost::Card("**[MVP+] Steve**".into())),
                message: POST,
            },
        ),
        (
            ChatLook::AsPlayer,
            Reply {
                author: webhook(),
                bridge_post: None,
                message: POST,
            },
        ),
    ];
    for (chat_look, reply) in cases {
        let (mut core, now) = connected_core_with((ranked(chat_look), steve_known()));
        assert_eq!(
            sends(core.handle(reply_to(reply), now)),
            [gc("Alice [to] Steve: hello")],
            "{chat_look:?}"
        );
    }
}

// Only a chat embed has no icon or the head of the named player.
#[test]
fn a_reply_to_an_embed_with_another_icon_names_nobody() {
    let (mut core, now) = connected_core_with((ranked(ChatLook::Embed), steve_known()));
    let reply = embed_post(Some("https://example.com/other.png"));
    assert_eq!(
        sends(core.handle(reply_to(reply), now)),
        [gc("Alice: hello")]
    );
}

const NO_WEBHOOK: &str = "Hybridge needs the Manage Webhooks permission in <#42> to post chat lines as the player, so it posts them as embeds for now. Give the bot Manage Webhooks in that channel, or pick another chat look on the Chat look page of /config.";

// The embed in place of a webhook's post has the head and the settings of the look.
fn embed_instead(text: &str) -> Action {
    Action::PostChat(ChatPost {
        channel: GUILD_CHANNEL,
        lines: RelayedLines::Embeds(vec![ChatEmbed {
            name: "Steve".into(),
            head: Some(HEAD.into()),
            color: Some(AQUA),
            text: text.into(),
            footer: Some("SWEAT".into()),
            time: None,
        }]),
        relayed: vec![Relayed {
            chat: Chat::Guild,
            messages: 1,
        }],
    })
}

fn as_the_player() -> Core {
    let settings = settings()
        .with_chat_look(ChatLook::AsPlayer)
        .with_chat_guild_rank(true);
    core_from((settings, steve_known()))
}

#[test]
fn without_manage_webhooks_a_post_as_the_player_goes_as_an_embed_with_one_alert() {
    for player_post in [PlayerPost::Text, PlayerPost::Card] {
        let settings = settings()
            .with_chat_look(ChatLook::AsPlayer)
            .with_player_post(player_post)
            .with_chat_guild_rank(true);
        let mut core = core_from((settings, steve_known()));
        let now = Instant::now();
        let first = relay(&mut core, steve_says("hi all"));
        let refused = Event::WebhookRefused(tag_of(&first));
        assert_eq!(
            core.handle(refused, now + Duration::from_secs(2)),
            [
                embed_instead("hi all"),
                alert(AlertKind::WebhookRefused, NO_WEBHOOK, RED)
            ],
            "{player_post:?}"
        );
        let later = now + Duration::from_secs(10);
        let posted = core.handle(steve_says("anyone?"), later);
        assert_eq!(
            without_last_seen(posted),
            [embed_instead("anyone?")],
            "{player_post:?}"
        );
    }
}

#[test]
fn a_name_that_discord_refuses_for_a_webhook_posts_an_embed() {
    let mut core = core_from(settings().with_chat_look(ChatLook::AsPlayer));
    let actions = relay(&mut core, line("Guild > DiscordFan [Member]: hi"));
    assert_eq!(
        actions,
        [Action::PostChat(ChatPost {
            channel: GUILD_CHANNEL,
            lines: RelayedLines::Embeds(vec![ChatEmbed {
                name: "DiscordFan".into(),
                head: Some("https://nmsr.nickac.dev/face/DiscordFan?width=128".into()),
                color: Some(GRAY),
                text: "hi".into(),
                footer: None,
                time: None,
            }]),
            relayed: vec![Relayed {
                chat: Chat::Guild,
                messages: 1,
            }],
        })]
    );
}

#[test]
fn the_chat_look_page_picks_the_look() {
    let (mut core, now) = ready_core_with((settings(), steve_known()));
    super::panel::open(&mut core, now);
    let actions = core.handle(
        super::panel::panel_press("set:relay.chat_look", &["player"], "b1"),
        now,
    );
    assert_eq!(
        super::setting_entries::audits(&actions),
        ["Chat look · Chat › Chat look\n**Before:** embed\n**After:** as the player"]
    );
    assert_eq!(
        untagged(relay(&mut core, steve_says("hi all"))),
        [untagged_post(Post::Chat(ChatPost {
            channel: GUILD_CHANNEL,
            lines: RelayedLines::Player {
                player: AsPlayer {
                    name: "Steve".into(),
                    avatar: HEAD.into(),
                },
                text: "hi all".into(),
            },
            relayed: vec![Relayed {
                chat: Chat::Guild,
                messages: 1,
            }],
        }))]
    );
}

fn manage_webhooks(granted: bool) -> Event {
    bot_access(BotAccess {
        manage_roles: true,
        manage_nicknames: true,
        channel_permissions: [((GUILD_CHANNEL, ChannelPermission::ManageWebhooks), granted)].into(),
        ..BotAccess::default()
    })
}

#[test]
fn without_manage_webhooks_posts_as_the_player_go_as_embeds_until_the_bot_gets_it() {
    let mut core = as_the_player();
    let now = Instant::now();
    let first = relay(&mut core, steve_says("hi all"));
    core.handle(Event::WebhookRefused(tag_of(&first)), now);
    core.handle(manage_webhooks(false), now);
    let opened = core.handle(
        super::panel::member_press("open:chat_look", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    let page = super::panel::text(super::panel::panel_of(&opened));
    assert!(page.starts_with("## Chat look\n"), "{page}");
    assert!(
        page.contains(
            "> ⚠️ **Posting as the player is off** until the bot has Manage Webhooks in <#42>."
        ),
        "{page}"
    );
    core.handle(manage_webhooks(true), now);
    assert_eq!(
        untagged(relay(&mut core, steve_says("anyone?"))),
        [untagged_post(Post::Chat(ChatPost {
            channel: GUILD_CHANNEL,
            lines: RelayedLines::Player {
                player: AsPlayer {
                    name: "Steve [SWEAT]".into(),
                    avatar: HEAD.into(),
                },
                text: "anyone?".into(),
            },
            relayed: vec![Relayed {
                chat: Chat::Guild,
                messages: 1,
            }],
        }))]
    );
}

const WEBHOOKS_FULL: &str = "<#42> has as many webhooks as Discord allows, so Hybridge can't post chat lines as the player there and posts them as embeds for now. Delete a webhook in that channel and wait up to an hour, or pick another chat look on the Chat look page of /config.";

fn posted_as_steve(text: &str) -> Action {
    untagged_post(Post::Chat(ChatPost {
        channel: GUILD_CHANNEL,
        lines: RelayedLines::Player {
            player: AsPlayer {
                name: "Steve [SWEAT]".into(),
                avatar: HEAD.into(),
            },
            text: text.into(),
        },
        relayed: vec![Relayed {
            chat: Chat::Guild,
            messages: 1,
        }],
    }))
}

fn full_channel_alert() -> Action {
    alert(AlertKind::WebhookRefused, WEBHOOKS_FULL, RED)
}

// The first line of a new core, which Discord answers with a full channel at the given time.
fn after_a_full_channel(now: Instant) -> Core {
    let mut core = as_the_player();
    let first = without_last_seen(core.handle(steve_says("hi all"), now));
    assert_eq!(
        core.handle(Event::WebhooksFull(tag_of(&first)), now),
        [embed_instead("hi all"), full_channel_alert()]
    );
    core
}

#[test]
fn in_a_channel_full_of_webhooks_the_lines_go_as_embeds_with_one_alert() {
    let now = Instant::now();
    let mut core = after_a_full_channel(now);
    for (seconds, text) in [(10, "anyone?"), (3599, "still there?")] {
        let line = core.handle(steve_says(text), now + Duration::from_secs(seconds));
        assert_eq!(without_last_seen(line), [embed_instead(text)]);
    }
}

#[test]
fn a_channel_still_full_after_an_hour_gets_one_more_try_and_no_second_alert() {
    let now = Instant::now();
    let mut core = after_a_full_channel(now);
    for hour in [1, 2] {
        let later = now + Duration::from_secs(3600 * hour);
        let retried = without_last_seen(core.handle(steve_says("anyone?"), later));
        let refused = Event::WebhooksFull(tag_of(&retried));
        assert_eq!(untagged(retried), [posted_as_steve("anyone?")]);
        assert_eq!(core.handle(refused, later), [embed_instead("anyone?")]);
        let next = core.handle(steve_says("hello?"), later + Duration::from_secs(10));
        assert_eq!(without_last_seen(next), [embed_instead("hello?")]);
    }
}

#[test]
fn a_channel_that_fills_up_again_after_a_post_as_the_player_gets_a_new_alert() {
    let now = Instant::now();
    let mut core = after_a_full_channel(now);
    let later = now + Duration::from_secs(3600);
    let retried = without_last_seen(core.handle(steve_says("anyone?"), later));
    let message = MessageRef {
        channel: GUILD_CHANNEL,
        message: POST,
    };
    core.handle(posted(&retried, Some(message)), later);
    let next = without_last_seen(core.handle(steve_says("hello?"), later));
    assert_eq!(
        core.handle(Event::WebhooksFull(tag_of(&next)), later),
        [embed_instead("hello?"), full_channel_alert()]
    );
}

#[test]
fn a_full_channel_without_manage_webhooks_gets_the_alert_about_the_permission() {
    let now = Instant::now();
    let mut core = after_a_full_channel(now);
    let later = now + Duration::from_secs(3600);
    let retried = without_last_seen(core.handle(steve_says("anyone?"), later));
    assert_eq!(
        core.handle(Event::WebhookRefused(tag_of(&retried)), later),
        [
            embed_instead("anyone?"),
            alert(AlertKind::WebhookRefused, NO_WEBHOOK, RED)
        ]
    );
}
