use super::*;

use super::head_emojis::{head, listed};

// Discord refuses an embed from a bot without Embed Links in the channel, but not a card.
fn embed_links(granted: bool) -> Event {
    bot_access(BotAccess {
        manage_roles: true,
        manage_nicknames: true,
        channel_permissions: [((GUILD_CHANNEL, ChannelPermission::EmbedLinks), granted)].into(),
        ..BotAccess::default()
    })
}

// The player directory knows Steve, and the bot has his head emoji.
fn with_steve(settings: Settings) -> Core {
    let mut core = core_from((settings, seen_members(&[(STEVE, "Steve", 1_600_000_000)])));
    core.handle(listed(&[(STEVE.as_str(), 77)]), Instant::now());
    core
}

fn post(lines: RelayedLines) -> Action {
    Action::PostChat(ChatPost {
        channel: GUILD_CHANNEL,
        lines,
        relayed: vec![Relayed {
            chat: Chat::Guild,
            messages: 1,
        }],
    })
}

// The embed's parts in a card: the small head for the embed's head, and the name in bold.
fn card_instead(text: &str) -> Action {
    post(RelayedLines::Card(Card {
        color: Some(GRAY),
        head: None,
        waits: None,
        sections: vec![format!("{}**Steve**", head(STEVE, 77)), text.into()],
        buttons: Vec::new(),
        footnote: None,
        spaced: true,
    }))
}

#[test]
fn the_embed_look_posts_a_card_where_the_bot_lacks_embed_links() {
    let mut core = with_steve(settings().with_chat_look(ChatLook::Embed));
    core.handle(embed_links(false), Instant::now());
    assert_eq!(
        relay(&mut core, line("Guild > Steve: hi")),
        [card_instead("hi")]
    );
    core.handle(embed_links(true), Instant::now());
    assert_eq!(
        relay(&mut core, line("Guild > Steve: hi")),
        [post(RelayedLines::Embeds(vec![embed(
            "Steve",
            GRAY,
            &["hi"]
        )]))]
    );
}

const NO_WEBHOOK: &str = "Hybridge needs the Manage Webhooks permission in <#42> to post chat lines as the player, so it posts them as cards for now. Give the bot Manage Webhooks in that channel, or pick another chat look on the Chat look page of /config.";

#[test]
fn without_embed_links_a_refused_post_as_the_player_goes_as_a_card() {
    let mut core = with_steve(settings().with_chat_look(ChatLook::AsPlayer));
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

#[test]
fn config_says_that_the_embed_look_needs_embed_links() {
    let (mut core, now) = connected_core_with(settings().with_chat_look(ChatLook::Embed));
    core.handle(embed_links(false), now);
    let problem = "⚠️ **The embed look is off** until the bot has Embed Links in <#42>.";
    let overview = super::panel::text(&super::panel::open(&mut core, now));
    assert!(overview.contains(&format!("↳ {problem}")), "{overview}");
    let opened = core.handle(
        super::panel::member_press("open:chat_look", &[], &[ADMIN_ROLE], false, "t2"),
        now,
    );
    let page = super::panel::text(super::panel::panel_of(&opened));
    assert!(page.contains(&format!("> {problem}")), "{page}");
    core.handle(embed_links(true), now);
    let overview = super::panel::text(&super::panel::open(&mut core, now));
    assert!(!overview.contains("Embed Links"), "{overview}");
}
