use super::*;

#[test]
fn guild_notifications_becomes_compact_embeds() {
    let cases = [
        (
            "Guild > Steve joined.",
            notification("Steve joined.", "Steve", GREEN),
        ),
        (
            "Guild > Steve left.",
            notification("Steve left.", "Steve", RED),
        ),
        (
            "[MVP+] Alex left the guild!",
            notification("[MVP+] Alex left the guild!", "Alex", RED),
        ),
        (
            "[VIP] Steve was kicked from the guild by [MVP++] Boss!",
            notification(
                "[VIP] Steve was kicked from the guild by [MVP++] Boss!",
                "Steve",
                RED,
            ),
        ),
        (
            "[VIP] Steve was promoted from Member to Officer",
            notification(
                "[VIP] Steve was promoted from Member to Officer",
                "Steve",
                GREEN,
            ),
        ),
        (
            "[VIP] Steve was demoted from Officer to Member",
            notification(
                "[VIP] Steve was demoted from Officer to Member",
                "Steve",
                RED,
            ),
        ),
        (
            "[MVP++] Boss has muted [VIP] Steve for 1h",
            notification("[MVP++] Boss has muted [VIP] Steve for 1h", "Steve", RED),
        ),
        (
            "[MVP++] Boss has unmuted [VIP] Steve",
            notification("[MVP++] Boss has unmuted [VIP] Steve", "Steve", GREEN),
        ),
        (
            "[MVP++] Boss has muted the guild chat for 30m",
            notification("[MVP++] Boss has muted the guild chat for 30m", "Boss", RED),
        ),
        (
            "[MVP++] Boss has unmuted the guild chat!",
            notification("[MVP++] Boss has unmuted the guild chat!", "Boss", GREEN),
        ),
        // From research of Hypixel's guild news lines, not captured.
        (
            "-----------------------------------------------------\n                  The Guild has reached Level 12!\n-----------------------------------------------------",
            guild_news("The Guild has reached Level 12!"),
        ),
        (
            "GUILD QUEST TIER 2 COMPLETED!",
            guild_news("GUILD QUEST TIER 2 COMPLETED!"),
        ),
        (
            "Guild > [MVP++] Boss gifted the MVP+ rank to Steve!",
            notification(
                "[MVP++] Boss gifted the MVP+ rank to Steve!",
                "Steve",
                GREEN,
            ),
        ),
        (
            "[MVP++] Boss gifted 30 Days of MVP++ to Steve!",
            notification(
                "[MVP++] Boss gifted 30 Days of MVP++ to Steve!",
                "Steve",
                GREEN,
            ),
        ),
    ];
    for (text, expected) in cases {
        let mut core = core_from(settings().with_login_notices(LoginNotices::On));
        let actions: Vec<Action> = without_saves(core.handle(line(text), Instant::now()))
            .into_iter()
            .filter(|action| !matches!(action, Action::Fetch(_)))
            .collect();
        assert_eq!(
            actions,
            [embeds_to(GUILD_CHANNEL, vec![expected])],
            "{text}"
        );
    }
}

#[test]
fn guild_notifications_follows_the_settings() {
    let promoted = "[VIP] Steve was promoted from Member to Officer";
    let notification_channel = NonZeroU64::new(77).unwrap();
    let mut core = core_from(settings().with_notification_channel(Some(notification_channel)));
    assert_eq!(
        without_last_seen(core.handle(line(promoted), Instant::now())),
        [embeds_to(
            notification_channel,
            vec![notification(promoted, "Steve", GREEN)]
        )]
    );
    let mut core = core_from(settings().with_notifications(false));
    assert_eq!(
        without_last_seen(core.handle(line(promoted), Instant::now())),
        []
    );
}

#[test]
fn guild_notifications_comes_after_waiting_lines() {
    let mut core = core_from(settings().with_login_notices(LoginNotices::On));
    let now = Instant::now();
    core.handle(line("Guild > [VIP] Steve: bye all"), now);
    assert_eq!(
        core.handle(line("Guild > Steve left."), now),
        [
            chat_post(
                GUILD_CHANNEL,
                vec![embed(Some("VIP"), "Steve", GRAY, &["bye all"])],
                Chat::Guild,
                1
            ),
            embeds_to(
                GUILD_CHANNEL,
                vec![notification("Steve left.", "Steve", RED)]
            ),
        ]
    );
}

fn guild_news(text: &str) -> Embed {
    Embed {
        icon_url: None,
        ..notification(text, "", GREEN)
    }
}

#[test]
fn a_player_who_joins_the_guild_gets_a_card_with_their_head() {
    let cases = [
        (
            "[VIP] Steve joined the guild!",
            "### 👋 [VIP] Steve joined the guild!",
            "Steve",
        ),
        (
            "Alex_2 joined the guild!",
            "### 👋 Alex\\_2 joined the guild!",
            "Alex_2",
        ),
    ];
    for (text, section, player) in cases {
        let mut core = core_from(settings());
        assert_eq!(
            without_last_seen(core.handle(line(text), Instant::now())),
            [join_card(section, player)],
            "{text}"
        );
    }
}
