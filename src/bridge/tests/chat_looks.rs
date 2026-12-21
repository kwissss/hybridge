use super::*;
use std::time::UNIX_EPOCH;

use super::head_emojis::{head, listed};

const AQUA: u32 = 0x55FFFF;
const PLUS_RED: u32 = 0xFF5555;
const TAG_GREEN: u32 = 0x00AA00;
const VIP_GREEN: u32 = 0x55FF55;
const HEAD: &str = "https://nmsr.nickac.dev/face/Steve?width=128";
const TIME: &str = "<t:1700000000:t>";

// The captured shape "Guild > [MVP+] Steve [SWEAT]: hi" in Hypixel's colors: the rank in aqua with
// its + in red, and the guild rank's tag in its own color.
fn steve_says(text: &str) -> Event {
    let line = format!("Guild > [MVP+] Steve [SWEAT]: {text}");
    let at = |part: &str| line.find(part).unwrap();
    let colors = vec![
        (0, 0x00AA00),
        (at("[MVP"), AQUA),
        (at("+]"), PLUS_RED),
        (at("] Steve"), AQUA),
        (at(" [SWEAT]"), TAG_GREEN),
        (at(": "), 0xFFFFFF),
    ];
    Event::ChatLine(ChatText { text: line, colors })
}

// A VIP without a guild rank tag.
fn vip_steve_says(text: &str) -> Event {
    let line = format!("Guild > [VIP] Steve: {text}");
    let colors = vec![(0, 0x00AA00), (8, VIP_GREEN), (19, 0xFFFFFF)];
    Event::ChatLine(ChatText { text: line, colors })
}

// The default look, apart from the embed that the tests' settings pick.
fn look() -> Settings {
    settings()
        .with_chat_look(ChatLook::Card)
        .with_chat_guild_rank(true)
}

// The player directory knows Steve, so a reply to his post finds his name by UUID, and the bot
// has Steve's head emoji.
fn looked(settings: Settings) -> Core {
    let mut core = core_from((settings, seen_members(&[(STEVE, "Steve", 1_600_000_000)])));
    core.handle(listed(&[(STEVE.as_str(), 77)]), Instant::now());
    core
}

fn post(lines: RelayedLines, messages: u32) -> Action {
    let post = ChatPost {
        channel: GUILD_CHANNEL,
        lines,
        relayed: vec![Relayed {
            chat: Chat::Guild,
            messages,
        }],
    };
    match post.lines {
        RelayedLines::Embeds(_) | RelayedLines::Card(_) => Action::PostChat(post),
        _ => untagged_post(Post::Chat(post)),
    }
}

fn card(sections: &[&str], head: Option<CardHead>, color: Option<u32>) -> RelayedLines {
    RelayedLines::Card(Card {
        color,
        head,
        waits: None,
        sections: sections.iter().map(|section| section.to_string()).collect(),
        buttons: Vec::new(),
        footnote: None,
        spaced: true,
    })
}

fn chat_embed(name: &str, text: &str) -> ChatEmbed {
    ChatEmbed {
        name: name.into(),
        head: Some(HEAD.into()),
        color: Some(AQUA),
        text: text.into(),
        footer: Some("SWEAT".into()),
        time: None,
    }
}

fn as_player(name: &str) -> AsPlayer {
    AsPlayer {
        name: name.into(),
        avatar: HEAD.into(),
    }
}

// The post of "hi all" in the default look.
fn default_card(text: &str) -> RelayedLines {
    let name = format!("{}**Steve**", head(STEVE, 77));
    card(&[&name, text, "-# SWEAT"], None, Some(AQUA))
}

#[test]
fn the_default_look_is_a_card_with_the_small_head_and_the_guild_rank() {
    let defaults = Settings::default()
        .with_guild_channel(Some(GUILD_CHANNEL))
        .with_wall_start(UNIX_EPOCH + Duration::from_secs(1_700_000_000));
    let mut core = looked(defaults);
    assert_eq!(
        untagged(relay(&mut core, steve_says("hi all"))),
        [post(default_card("hi all"), 1)]
    );
}

#[test]
fn a_card_shows_what_its_settings_ask_for() {
    let small = format!("{}**Steve**", head(STEVE, 77));
    let small = small.as_str();
    let ranked = format!("{}**[MVP+] Steve**", head(STEVE, 77));
    let both = format!("-# SWEAT · {TIME}");
    let time = format!("-# {TIME}");
    let large = Some(CardHead::Thumbnail(STEVE));
    let cases = [
        (
            "no head",
            look().with_card_head(HeadSize::Off),
            card(&["**Steve**", "hi", "-# SWEAT"], None, Some(AQUA)),
        ),
        (
            "large head",
            look().with_card_head(HeadSize::Large),
            card(&["**Steve**", "hi", "-# SWEAT"], large, Some(AQUA)),
        ),
        (
            "time",
            look().with_chat_time(true),
            card(&[small, "hi", &both], None, Some(AQUA)),
        ),
        (
            "time without the guild rank",
            look().with_chat_time(true).with_chat_guild_rank(false),
            card(&[small, "hi", &time], None, Some(AQUA)),
        ),
        (
            "Hypixel rank",
            look().with_chat_hypixel_rank(true),
            card(&[&ranked, "hi", "-# SWEAT"], None, Some(AQUA)),
        ),
        (
            "no ranks",
            look().with_chat_guild_rank(false),
            card(&[small, "hi"], None, Some(AQUA)),
        ),
    ];
    for (case, settings, expected) in cases {
        let mut core = looked(settings);
        assert_eq!(
            untagged(relay(&mut core, steve_says("hi"))),
            [post(expected, 1)],
            "{case}"
        );
    }
}

#[test]
fn the_color_comes_from_the_part_of_the_name_that_its_setting_picks() {
    let cases = [
        (ChatColor::Rank, Some(AQUA)),
        (ChatColor::Plus, Some(PLUS_RED)),
        (ChatColor::GuildRank, Some(TAG_GREEN)),
        (ChatColor::Plain, None),
    ];
    for (color, expected) in cases {
        let mut core = looked(look().with_card_head(HeadSize::Off).with_chat_color(color));
        assert_eq!(
            untagged(relay(&mut core, steve_says("hi"))),
            [post(
                card(&["**Steve**", "hi", "-# SWEAT"], None, expected),
                1
            )],
            "{color:?}"
        );
    }
}

// A VIP has no + of MVP+, and a member whose rank has no tag shows no guild rank.
#[test]
fn without_a_plus_or_a_tag_the_color_is_the_ranks() {
    for color in [ChatColor::Rank, ChatColor::Plus, ChatColor::GuildRank] {
        let mut core = looked(look().with_card_head(HeadSize::Off).with_chat_color(color));
        assert_eq!(
            untagged(relay(&mut core, vip_steve_says("hi"))),
            [post(card(&["**Steve**", "hi"], None, Some(VIP_GREEN)), 1)],
            "{color:?}"
        );
    }
}

#[test]
fn an_embed_shows_what_its_settings_ask_for() {
    let embed = || look().with_chat_look(ChatLook::Embed);
    let cases = [
        ("defaults", embed(), chat_embed("Steve", "hi")),
        (
            "no head",
            embed().with_embed_head(false),
            ChatEmbed {
                head: None,
                ..chat_embed("Steve", "hi")
            },
        ),
        (
            "time",
            embed().with_chat_time(true),
            ChatEmbed {
                time: Some(1_700_000_000),
                ..chat_embed("Steve", "hi")
            },
        ),
        (
            "Hypixel rank",
            embed().with_chat_hypixel_rank(true),
            chat_embed("[MVP+] Steve", "hi"),
        ),
        (
            "no guild rank and no color",
            embed()
                .with_chat_guild_rank(false)
                .with_chat_color(ChatColor::Plain),
            ChatEmbed {
                footer: None,
                color: None,
                ..chat_embed("Steve", "hi")
            },
        ),
    ];
    for (case, settings, expected) in cases {
        let mut core = looked(settings);
        assert_eq!(
            untagged(relay(&mut core, steve_says("hi"))),
            [post(RelayedLines::Embeds(vec![expected]), 1)],
            "{case}"
        );
    }
}

// A webhook's post shows the ranks in its name, and only a card has a color.
#[test]
fn a_post_as_the_player_shows_the_ranks_in_its_name() {
    let player = || look().with_chat_look(ChatLook::AsPlayer);
    let text = |name: &str| RelayedLines::Player {
        player: as_player(name),
        text: "hi".into(),
    };
    let lines_card = |color| RelayedLines::PlayerCard {
        player: as_player("Steve [SWEAT]"),
        card: Card {
            spaced: false,
            ..match card(&["hi"], None, color) {
                RelayedLines::Card(card) => card,
                _ => unreachable!(),
            }
        },
    };
    let cases = [
        ("defaults", player(), text("Steve [SWEAT]")),
        (
            "Hypixel rank",
            player().with_chat_hypixel_rank(true),
            text("[MVP+] Steve [SWEAT]"),
        ),
        (
            "no guild rank",
            player().with_chat_guild_rank(false),
            text("Steve"),
        ),
        (
            "card",
            player().with_player_post(PlayerPost::Card),
            lines_card(Some(AQUA)),
        ),
        (
            "card without a color",
            player()
                .with_player_post(PlayerPost::Card)
                .with_chat_color(ChatColor::Plain),
            lines_card(None),
        ),
    ];
    for (case, settings, expected) in cases {
        let mut core = looked(settings);
        assert_eq!(
            untagged(relay(&mut core, steve_says("hi"))),
            [post(expected, 1)],
            "{case}"
        );
    }
}

// Captured on 2026-12-19, with a made-up message: Hypixel's warning after a message that mentions
fn embed_links(granted: bool) -> Event {
    bot_access(BotAccess {
        manage_roles: true,
        manage_nicknames: true,
        channel_permissions: [((GUILD_CHANNEL, ChannelPermission::EmbedLinks), granted)].into(),
        ..BotAccess::default()
    })
}

// The embed's parts in a card: the small head for the embed's head, and the name in bold.
fn card_instead(text: &str) -> Action {
    let name = format!("{}**Steve**", head(STEVE, 77));
    post(card(&[&name, text], None, Some(GRAY)), 1)
}

#[test]
fn the_embed_look_posts_a_card_where_the_bot_lacks_embed_links() {
    let mut core = looked(settings().with_chat_look(ChatLook::Embed));
    core.handle(embed_links(false), Instant::now());
    assert_eq!(
        relay(&mut core, line("Guild > Steve: hi")),
        [card_instead("hi")]
    );
    core.handle(embed_links(true), Instant::now());
    assert_eq!(
        relay(&mut core, line("Guild > Steve: hi")),
        [post(
            RelayedLines::Embeds(vec![embed("Steve", GRAY, &["hi"])]),
            1
        )]
    );
}

const NO_WEBHOOK: &str = "Hybridge needs the Manage Webhooks permission in <#42> to post chat lines as the player, so it posts them as cards for now. Give the bot Manage Webhooks in that channel, or pick another chat look on the Chat look page of /config.";

#[test]
fn without_embed_links_a_refused_post_as_the_player_goes_as_a_card() {
    let mut core = looked(settings().with_chat_look(ChatLook::AsPlayer));
    let now = Instant::now();
    core.handle(embed_links(false), now);
    let first = relay(&mut core, line("Guild > Steve: hi"));
    assert_eq!(
        core.handle(Event::WebhookRefused(tag_of(&first)), now),
        [
            card_instead("hi"),
            alert(AlertKind::WebhookRefused, NO_WEBHOOK, RED)
        ]
    );
    assert_eq!(
        relay(&mut core, line("Guild > Steve: anyone?")),
        [card_instead("anyone?")]
    );
}

// Discord comes in the same line, after a line break. A player cannot type a line break.
#[test]
fn hypixels_warning_after_a_message_is_not_relayed() {
    let mut core = looked(look());
    let said = steve_says(
        "come to our discord\nPlease be mindful of Discord links in chat as they may pose a security risk",
    );
    assert_eq!(
        relay(&mut core, said),
        [post(default_card("come to our discord"), 1)]
    );
}

const LOOKS: [ChatLook; 3] = [ChatLook::Card, ChatLook::Embed, ChatLook::AsPlayer];

// The post of `text` in each look with its default settings.
fn in_look(look: ChatLook, text: &str) -> RelayedLines {
    match look {
        ChatLook::Card => default_card(text),
        ChatLook::Embed => RelayedLines::Embeds(vec![chat_embed("Steve", text)]),
        ChatLook::AsPlayer => RelayedLines::Player {
            player: as_player("Steve [SWEAT]"),
            text: text.into(),
        },
    }
}

// Each look shows the game text as Discord markdown, so `said` must show as `shown`.
fn shows_in_each_look(said: &str, shown: &str) {
    for chat_look in LOOKS {
        let mut core = looked(look().with_chat_look(chat_look));
        assert_eq!(
            untagged(relay(&mut core, steve_says(said))),
            [post(in_look(chat_look, shown), 1)],
            "{chat_look:?}: {said}"
        );
    }
}

#[test]
fn bold_italics_underline_strikethrough_and_spoilers_pass_through() {
    let said = "**bold** *italics* _italics_ __underline__ ~~gone~~ ||secret||";
    shows_in_each_look(said, said);
}

#[test]
fn a_heading_shows_as_text() {
    shows_in_each_look("# BIG", "\\# BIG");
    shows_in_each_look("## Big", "\\## Big");
    shows_in_each_look("### big", "\\### big");
}

#[test]
fn subtext_shows_as_text() {
    shows_in_each_look("-# small", "\\-# small");
}

#[test]
fn a_block_quote_shows_as_text() {
    shows_in_each_look("> quoted", "\\> quoted");
    shows_in_each_look(">>> all quoted", "\\>>> all quoted");
}

#[test]
fn a_masked_link_shows_its_text_and_url() {
    shows_in_each_look(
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
        shows_in_each_look(said, shown);
    }
}

// Without this, a backslash before `<` or `[` would itself be escaped by the one the bridge adds.
#[test]
fn a_backslash_shows_as_text() {
    shows_in_each_look("\\<t:0:R>", "\\\\\\<t:0:R>");
}

// The page shows each setting of the chat look under it, and only while it applies.
#[test]
fn the_chat_look_page_shows_the_settings_of_the_picked_look() {
    let shared = ["↳ Hypixel rank", "↳ Guild rank"];
    let cases = [
        (
            ChatLook::Card,
            PlayerPost::Text,
            vec!["↳ Head", "↳ Time"],
            true,
        ),
        (
            ChatLook::Embed,
            PlayerPost::Text,
            vec!["↳ Head", "↳ Time"],
            true,
        ),
        (
            ChatLook::AsPlayer,
            PlayerPost::Text,
            vec!["↳ Message"],
            false,
        ),
        (
            ChatLook::AsPlayer,
            PlayerPost::Card,
            vec!["↳ Message"],
            true,
        ),
    ];
    for (chat_look, player_post, own, color) in cases {
        let settings = look()
            .with_chat_look(chat_look)
            .with_player_post(player_post);
        let (mut core, now) = ready_core_with(settings);
        let opened = core.handle(
            super::panel::member_press("open:chat_look", &[], &[ADMIN_ROLE], false, "t1"),
            now,
        );
        let page = super::panel::text(super::panel::panel_of(&opened));
        let titles: Vec<&str> = page
            .lines()
            .filter_map(|line| line.strip_prefix("**")?.strip_suffix("**"))
            .collect();
        let mut expected = vec!["Chat look"];
        expected.extend(own);
        expected.extend(shared);
        if color {
            expected.push("↳ Color");
        }
        assert_eq!(titles, expected, "{chat_look:?} {player_post:?}");
    }
}

// The settings whose controls the chat look page draws, by their names in the variables.
fn chat_look_page(settings: Settings) -> Vec<String> {
    let (mut core, now) = ready_core_with(settings);
    let opened = core.handle(
        super::panel::member_press("open:chat_look", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    let ids = super::panel::panel_of(&opened)
        .blocks
        .iter()
        .flat_map(|block| match block {
            Block::Section { button, .. } => vec![&button.id],
            Block::Buttons(buttons) => buttons.iter().map(|button| &button.id).collect(),
            Block::Select(Select::Choice { id, .. }) => vec![id],
            _ => Vec::new(),
        });
    ids.filter_map(|id| {
        let (_, setting) = id.split_once(":toggle:").or(id.split_once(":set:"))?;
        Some(setting.to_string())
    })
    .collect()
}

// A setting of the chat look by its name, and a change to it.
type Change = (&'static str, fn(Settings) -> Settings);

// Each look's page shows a setting of the chat look exactly when a change to it changes the post.
#[test]
fn the_chat_look_page_shows_the_settings_that_change_the_post() {
    let changes: [Change; 7] = [
        ("relay.card_head", |s| s.with_card_head(HeadSize::Large)),
        ("relay.embed_head", |s| s.with_embed_head(false)),
        ("relay.player_post", |s| {
            let other = match s.player_post() {
                PlayerPost::Text => PlayerPost::Card,
                PlayerPost::Card => PlayerPost::Text,
            };
            s.with_player_post(other)
        }),
        ("relay.chat_time", |s| s.with_chat_time(true)),
        ("relay.hypixel_rank", |s| s.with_chat_hypixel_rank(true)),
        ("relay.guild_rank", |s| s.with_chat_guild_rank(false)),
        ("relay.chat_color", |s| s.with_chat_color(ChatColor::Plain)),
    ];
    let posted = |settings| untagged(relay(&mut looked(settings), steve_says("hi")));
    for chat_look in LOOKS {
        for player_post in [PlayerPost::Text, PlayerPost::Card] {
            let settings = look()
                .with_chat_look(chat_look)
                .with_player_post(player_post);
            let shown = chat_look_page(settings.clone());
            let before = posted(settings.clone());
            for (setting, change) in changes {
                assert_eq!(
                    shown.iter().any(|name| name == setting),
                    posted(change(settings.clone())) != before,
                    "{setting} in {chat_look:?} with {player_post:?}"
                );
            }
        }
    }
}

// Discord refuses a file from a bot without Attach Files, and the large head is a file.
#[test]
fn a_large_head_shows_only_where_the_bot_may_attach_files() {
    let cases = [(true, Some(CardHead::Thumbnail(STEVE))), (false, None)];
    for (granted, head) in cases {
        let mut core = looked(look().with_card_head(HeadSize::Large));
        core.handle(
            bot_access(BotAccess {
                channel_permissions: [((GUILD_CHANNEL, ChannelPermission::AttachFiles), granted)]
                    .into(),
                ..BotAccess::default()
            }),
            Instant::now(),
        );
        assert_eq!(
            untagged(relay(&mut core, steve_says("hi"))),
            [post(
                card(&["**Steve**", "hi", "-# SWEAT"], head, Some(AQUA)),
                1
            )],
            "{granted}"
        );
    }
}
