use std::io::ErrorKind;

use super::feature_permissions::channels;
use super::*;
use crate::config::resolve;

// From research of Hypixel's guild news lines, not captured.
pub(super) const LEVEL_UP: &str = "-----------------------------------------------------\n                  The Guild has reached Level 12!\n-----------------------------------------------------";

// With its bold parts.
pub(super) fn notification_text(text: &str, color: u32) -> Card {
    Card {
        sections: vec![text.into()],
        ..notification("", color)
    }
}

#[test]
fn guild_notifications_become_compact_cards() {
    let cases = [
        (
            "Guild > Steve joined.",
            login_card("", "Steve", "joined.", GREEN),
        ),
        ("Guild > Steve left.", login_card("", "Steve", "left.", RED)),
        (
            "[MVP+] Alex left the guild!",
            notification_text("**[MVP+] Alex** left the guild!", RED),
        ),
        (
            "[VIP] Steve was kicked from the guild by [MVP++] Boss!",
            notification_text(
                "**[VIP] Steve** was kicked from the guild by [MVP++] Boss!",
                RED,
            ),
        ),
        (
            "[VIP] Steve was promoted from Member to Officer",
            notification_text("**[VIP] Steve** was promoted from Member to Officer", GREEN),
        ),
        (
            "-----------------------------------------------------\n[VIP] Steve was promoted from Member to Officer\n\n-----------------------------------------------------",
            notification_text("**[VIP] Steve** was promoted from Member to Officer", GREEN),
        ),
        (
            "[VIP] Steve was demoted from Officer to Member",
            notification_text("**[VIP] Steve** was demoted from Officer to Member", RED),
        ),
        (
            "[MVP+] Alex transferred Guild Master rank to [MVP+] Steve",
            notification_text(
                "[MVP+] Alex transferred Guild Master rank to **[MVP+] Steve**",
                GREEN,
            ),
        ),
        (
            "[MVP++] Boss has muted [VIP] Steve for 1h",
            notification_text("[MVP++] Boss muted **[VIP] Steve** for 1h", RED),
        ),
        (
            "[MVP++] Boss has unmuted [VIP] Steve",
            notification_text("[MVP++] Boss unmuted **[VIP] Steve**", GREEN),
        ),
        (
            "[MVP++] Boss has muted the guild chat for 30m",
            notification_text("[MVP++] Boss muted the guild chat for **30m**", RED),
        ),
        (
            "[MVP++] Boss has unmuted the guild chat!",
            notification_text("[MVP++] Boss unmuted the guild chat", GREEN),
        ),
        (
            LEVEL_UP,
            notification_text("The guild has reached level **12**!", GREEN),
        ),
        (
            "GUILD QUEST TIER 2 COMPLETED!",
            notification_text("Guild quest tier **2** completed!", GREEN),
        ),
        (
            "Guild > [MVP++] Boss gifted the MVP+ rank to Steve!",
            notification_text("[MVP++] Boss gifted the MVP+ rank to **Steve**!", GREEN),
        ),
        (
            "[MVP++] Boss gifted 30 Days of MVP++ to Steve!",
            notification_text("[MVP++] Boss gifted 30 Days of MVP++ to **Steve**!", GREEN),
        ),
    ];
    for (text, expected) in cases {
        let mut core = core_from(settings().with_login_notices(LoginNotices::On));
        let actions: Vec<Action> =
            without_saves(after_the_wait(&mut core, line(text), Instant::now()))
                .into_iter()
                .filter(|action| !matches!(action, Action::Fetch(_)))
                .collect();
        assert_eq!(actions, [card_to(GUILD_CHANNEL, expected)], "{text}");
    }
}

// The database of an older install can still hold a channel for the guild notifications.
#[test]
fn a_stored_notification_channel_has_no_effect() {
    let stored = [
        ("discord.guild_channel", GUILD_CHANNEL),
        ("guild_notifications.channel", OTHER_CHANNEL),
    ]
    .map(|(name, channel)| (name.to_owned(), channel.to_string()));
    let token = ("HYBRIDGE__DISCORD__TOKEN".into(), "token".into());
    let config = resolve([token], &stored, |_| Err(ErrorKind::NotFound.into())).unwrap();
    assert_eq!(config.unreadable, []);
    let start = wall(0);
    let settings = Settings::new(
        ByKey::default(),
        start,
        None,
        0,
        false,
        None,
        &config.settings,
    )
    .with_hypixel_status(false)
    .with_skyblock_updates(false)
    .with_patch_notes(false);
    let mut core = core_from(settings);
    let joined = line("[VIP] Steve joined the guild!");
    assert_eq!(
        without_last_seen(after_the_wait(&mut core, joined, Instant::now())),
        [join_card("### 👋 [VIP] Steve joined the guild!")]
    );
}

#[test]
fn a_guild_notification_posts_only_while_the_bot_can_post_in_the_guild_channel() {
    let cases = [
        "[VIP] Steve was promoted from Member to Officer",
        "Guild > Steve joined.",
    ];
    for text in cases {
        for can_post in [false, true] {
            let mut core = core_from(settings());
            let now = Instant::now();
            core.handle(channels(&[(GUILD_CHANNEL.get(), can_post)]), now);
            let actions = without_last_seen(after_the_wait(&mut core, line(text), now));
            assert_eq!(actions.len(), usize::from(can_post), "{text}: {actions:?}");
        }
    }
}

#[test]
fn a_guild_notification_comes_after_the_lines_before_it() {
    let mut core = core_from(settings().with_login_notices(LoginNotices::On));
    let now = Instant::now();
    assert_eq!(
        untagged(without_last_seen(
            core.handle(line("Guild > [VIP] Steve: bye all"), now)
        )),
        [chat_post(
            GUILD_CHANNEL,
            said_card("Steve", GRAY, &["bye all"]),
            Chat::Guild,
            1
        )]
    );
    assert_eq!(
        after_the_wait(&mut core, line("Guild > Steve left."), now),
        [card_to(
            GUILD_CHANNEL,
            login_card("", "Steve", "left.", RED)
        )]
    );
}

#[test]
fn a_player_who_joins_the_guild_gets_a_card() {
    let cases = [
        (
            "[VIP] Steve joined the guild!",
            "### 👋 [VIP] Steve joined the guild!",
        ),
        (
            "Alex_2 joined the guild!",
            "### 👋 Alex\\_2 joined the guild!",
        ),
    ];
    for (text, section) in cases {
        let mut core = core_from(settings());
        assert_eq!(
            without_last_seen(after_the_wait(&mut core, line(text), Instant::now())),
            [join_card(section)],
            "{text}"
        );
    }
}
