use super::head_emojis::{head, listed};
use super::*;

const POST: NonZeroU64 = NonZeroU64::new(900).unwrap();
const HEAD: &str = "https://nmsr.nickac.dev/face/Steve?width=128";
const AQUA: u32 = 0x55FFFF;

// The captured shape "Guild > [MVP+] Steve [SWEAT]: hi", with the rank in aqua.
fn steve_says(text: &str) -> Event {
    Event::ChatLine(ChatText {
        text: format!("Guild > [MVP+] Steve [SWEAT]: {text}"),
        colors: vec![(0, 0x00AA00), (8, AQUA)],
        sender: None,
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

// A webhook posts as the player, so the bridge finds the player of a reply to it by the message
// ID of the post. The bot's card names the player itself.
#[test]
fn a_reply_to_a_relayed_line_names_the_player_in_each_look() {
    let card = |first: &str| Reply {
        author: bot(),
        user: NonZeroU64::new(8).unwrap(),
        bridge_post: Some(first.into()),
        message: POST,
    };
    let cases = [
        (ChatLook::Card, card("**[MVP+] Steve**")),
        (
            ChatLook::Card,
            card(&format!("<:{STEVE}:77>\u{2002}**[MVP+] Steve**")),
        ),
        (
            ChatLook::AsPlayer,
            Reply {
                author: webhook(),
                user: NonZeroU64::new(8).unwrap(),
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
                user: NonZeroU64::new(8).unwrap(),
                bridge_post: Some("**[MVP+] Steve**".into()),
                message: POST,
            },
        ),
        (
            ChatLook::AsPlayer,
            Reply {
                author: webhook(),
                user: NonZeroU64::new(8).unwrap(),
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

fn no_webhook(at: u64) -> Action {
    let facts = [
        ("Channel", "<#42>"),
        (
            "Effect",
            "Hybridge posts chat lines as cards for now, and not as the player.",
        ),
        (
            "What to do",
            "Give the bot Manage Webhooks in that channel. Or pick another chat look on the Chat look page in `/config`.",
        ),
    ];
    look_alert(&facts, at)
}

fn look_alert(facts: &[(&str, &str)], at: u64) -> Action {
    let card = log_card("❌", "Chat look not possible", RED, None, facts, at);
    log_alert(AlertKind::WebhookRefused, card)
}

// The card in place of a webhook's post has the small head and no time, whatever the settings of
// the card look say.
fn card_instead(name: &str, text: &str, color: u32, tag: Option<&str>) -> Action {
    let mut sections = vec![format!("{}**{name}**", head(STEVE, 77)), text.into()];
    sections.extend(tag.map(|tag| format!("-# {tag}")));
    untagged_post(Post::Chat(ChatPost {
        channel: GUILD_CHANNEL,
        lines: RelayedLines::Card(Card {
            color: Some(color),
            head: None,
            waits: None,
            sections,
            buttons: Vec::new(),
            footnote: None,
            spaced: true,
            undivided_buttons: false,
        }),
        pings: Vec::new(),
        relayed: vec![Relayed {
            chat: Chat::Guild,
            messages: 1,
        }],
    }))
}

fn steves_card(text: &str) -> Action {
    card_instead("Steve", text, AQUA, Some("SWEAT"))
}

// The bot has the head emoji of the player whom the bridge knows.
fn core_with_head(settings: Settings, kept: Kept) -> Core {
    let mut core = core_from((settings, kept));
    core.handle(listed(&[(STEVE.as_str(), 77)]), Instant::now());
    core
}

fn as_the_player() -> Core {
    let settings = settings()
        .with_chat_look(ChatLook::AsPlayer)
        .with_chat_guild_rank(true)
        .with_card_head(HeadSize::Large)
        .with_chat_time(true);
    core_with_head(settings, steve_known())
}

#[test]
fn without_manage_webhooks_a_post_as_the_player_goes_as_a_card_with_one_alert() {
    for player_post in [PlayerPost::Text, PlayerPost::Card] {
        let settings = settings()
            .with_chat_look(ChatLook::AsPlayer)
            .with_player_post(player_post)
            .with_chat_guild_rank(true);
        let mut core = core_with_head(settings, steve_known());
        let now = Instant::now();
        let first = relay(&mut core, steve_says("hi all"));
        let refused = Event::WebhookRefused(tag_of(&first));
        assert_eq!(
            untagged(core.handle(refused, now + Duration::from_secs(2))),
            [steves_card("hi all"), no_webhook(2)],
            "{player_post:?}"
        );
        let later = now + Duration::from_secs(10);
        let posted = core.handle(steve_says("anyone?"), later);
        assert_eq!(
            untagged(without_last_seen(posted)),
            [steves_card("anyone?")],
            "{player_post:?}"
        );
    }
}

#[test]
fn a_name_that_discord_refuses_for_a_webhook_posts_a_card() {
    let known = seen_members(&[(STEVE, "DiscordFan", 1_600_000_000)]);
    let mut core = core_with_head(settings().with_chat_look(ChatLook::AsPlayer), known);
    let actions = relay(&mut core, line("Guild > DiscordFan [Member]: hi"));
    assert_eq!(
        untagged(actions),
        [card_instead("DiscordFan", "hi", GRAY, None)]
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
        ["Chat look · Chat › Chat look\n**Before** · card\n**After** · as the player"]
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
            pings: Vec::new(),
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
fn without_manage_webhooks_posts_as_the_player_go_as_cards_until_the_bot_gets_it() {
    let mut core = as_the_player();
    let now = Instant::now();
    core.handle(manage_webhooks(false), now);
    let opened = core.handle(
        super::panel::member_press("open:chat_look", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    let page = super::panel::text(super::panel::panel_of(&opened));
    assert!(page.starts_with("## Chat look\n"), "{page}");
    assert!(
        page.contains(
            "> ⚠️ **Posting as the player is off** until the bot has Manage Webhooks in <#42>. \
             Chat lines show as cards for now."
        ),
        "{page}"
    );
    assert_eq!(
        untagged(relay(&mut core, steve_says("hello?"))),
        [steves_card("hello?")]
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
            pings: Vec::new(),
            relayed: vec![Relayed {
                chat: Chat::Guild,
                messages: 1,
            }],
        }))]
    );
}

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
        pings: Vec::new(),
        relayed: vec![Relayed {
            chat: Chat::Guild,
            messages: 1,
        }],
    }))
}

fn full_channel_alert(at: u64) -> Action {
    let facts = [
        ("Channel", "<#42>"),
        (
            "Effect",
            "Chat lines show as cards for now, because the channel has no room for another webhook.",
        ),
        (
            "What to do",
            "Delete a webhook in that channel. Then wait up to an hour.",
        ),
    ];
    look_alert(&facts, at)
}

// The first line of a new core, which Discord answers with a full channel at the given time.
fn after_a_full_channel(now: Instant) -> Core {
    let mut core = as_the_player();
    let first = without_last_seen(core.handle(steve_says("hi all"), now));
    assert_eq!(
        untagged(core.handle(Event::WebhooksFull(tag_of(&first)), now)),
        [steves_card("hi all"), full_channel_alert(0)]
    );
    core
}

#[test]
fn in_a_channel_full_of_webhooks_the_lines_go_as_cards_with_one_alert() {
    let now = Instant::now();
    let mut core = after_a_full_channel(now);
    for (seconds, text) in [(10, "anyone?"), (3599, "still there?")] {
        let line = core.handle(steve_says(text), now + Duration::from_secs(seconds));
        assert_eq!(untagged(without_last_seen(line)), [steves_card(text)]);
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
        assert_eq!(
            untagged(core.handle(refused, later)),
            [steves_card("anyone?")]
        );
        let next = core.handle(steve_says("hello?"), later + Duration::from_secs(10));
        assert_eq!(untagged(without_last_seen(next)), [steves_card("hello?")]);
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
        untagged(core.handle(Event::WebhooksFull(tag_of(&next)), later)),
        [steves_card("hello?"), full_channel_alert(3599)]
    );
}

#[test]
fn a_channel_that_fills_up_again_after_a_post_without_an_id_gets_a_new_alert() {
    let now = Instant::now();
    let mut core = after_a_full_channel(now);
    let later = now + Duration::from_secs(3600);
    let retried = without_last_seen(core.handle(steve_says("anyone?"), later));
    core.handle(Event::PostedWithoutId(tag_of(&retried)), later);
    let next = without_last_seen(core.handle(steve_says("hello?"), later));
    assert_eq!(
        untagged(core.handle(Event::WebhooksFull(tag_of(&next)), later)),
        [steves_card("hello?"), full_channel_alert(3599)]
    );
}

#[test]
fn a_full_channel_without_manage_webhooks_gets_the_alert_about_the_permission() {
    let now = Instant::now();
    let mut core = after_a_full_channel(now);
    let later = now + Duration::from_secs(3600);
    let retried = without_last_seen(core.handle(steve_says("anyone?"), later));
    assert_eq!(
        untagged(core.handle(Event::WebhookRefused(tag_of(&retried)), later)),
        [steves_card("anyone?"), no_webhook(3599)]
    );
}

// Only a post that went through the webhook shows that Discord takes it again.
#[test]
fn a_named_card_after_a_refusal_brings_no_webhook_try_and_no_second_alert() {
    let refusals: [fn(PostTag) -> Event; 2] = [Event::WebhooksFull, Event::WebhookRefused];
    for refusal in refusals {
        let mut core = as_the_player();
        let now = Instant::now();
        let first = without_last_seen(core.handle(steve_says("hi all"), now));
        let refused = refusal(tag_of(&first));
        let mut card = core.handle(refused, now);
        assert!(matches!(card.pop(), Some(Action::Alert { .. })), "{card:?}");
        for (seconds, text) in [(1, "anyone?"), (2, "still there?")] {
            let later = now + Duration::from_secs(seconds);
            let named = MessageRef {
                channel: GUILD_CHANNEL,
                message: NonZeroU64::new(900 + seconds).unwrap(),
            };
            core.handle(posted(&card, Some(named)), later);
            card = without_last_seen(core.handle(steve_says(text), later));
            let [Action::Post { post, .. }] = &card[..] else {
                panic!("{card:?}");
            };
            assert!(
                matches!(post, Post::Chat(post) if matches!(post.lines, RelayedLines::Card(_))),
                "{post:?}"
            );
        }
    }
}
