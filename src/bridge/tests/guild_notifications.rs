use super::*;

// From research of Hypixel's guild news lines, not captured.
pub(super) const LEVEL_UP: &str = "-----------------------------------------------------\n                  The Guild has reached Level 12!\n-----------------------------------------------------";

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
            notification("[MVP+] Alex left the guild!", RED),
        ),
        (
            "[VIP] Steve was kicked from the guild by [MVP++] Boss!",
            notification(
                "[VIP] Steve was kicked from the guild by [MVP++] Boss!",
                RED,
            ),
        ),
        (
            "[VIP] Steve was promoted from Member to Officer",
            notification("[VIP] Steve was promoted from Member to Officer", GREEN),
        ),
        (
            "-----------------------------------------------------\n[VIP] Steve was promoted from Member to Officer\n\n-----------------------------------------------------",
            notification("[VIP] Steve was promoted from Member to Officer", GREEN),
        ),
        (
            "[VIP] Steve was demoted from Officer to Member",
            notification("[VIP] Steve was demoted from Officer to Member", RED),
        ),
        (
            "[MVP++] Boss has muted [VIP] Steve for 1h",
            notification("[MVP++] Boss has muted [VIP] Steve for 1h", RED),
        ),
        (
            "[MVP++] Boss has unmuted [VIP] Steve",
            notification("[MVP++] Boss has unmuted [VIP] Steve", GREEN),
        ),
        (
            "[MVP++] Boss has muted the guild chat for 30m",
            notification("[MVP++] Boss has muted the guild chat for 30m", RED),
        ),
        (
            "[MVP++] Boss has unmuted the guild chat!",
            notification("[MVP++] Boss has unmuted the guild chat!", GREEN),
        ),
        (LEVEL_UP, guild_news("The Guild has reached Level 12!")),
        (
            "GUILD QUEST TIER 2 COMPLETED!",
            guild_news("GUILD QUEST TIER 2 COMPLETED!"),
        ),
        (
            "Guild > [MVP++] Boss gifted the MVP+ rank to Steve!",
            notification("[MVP++] Boss gifted the MVP+ rank to Steve!", GREEN),
        ),
        (
            "[MVP++] Boss gifted 30 Days of MVP++ to Steve!",
            notification("[MVP++] Boss gifted 30 Days of MVP++ to Steve!", GREEN),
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

#[test]
fn guild_notifications_go_to_their_own_channel() {
    let promoted = "[VIP] Steve was promoted from Member to Officer";
    let notification_channel = NonZeroU64::new(77).unwrap();
    let mut core = core_from(settings().with_notification_channel(Some(notification_channel)));
    assert_eq!(
        without_last_seen(after_the_wait(&mut core, line(promoted), Instant::now())),
        [card_to(notification_channel, notification(promoted, GREEN))]
    );
}

#[test]
fn a_guild_notification_comes_after_the_lines_before_it() {
    let mut core = core_from(settings().with_login_notices(LoginNotices::On));
    let now = Instant::now();
    assert_eq!(
        without_last_seen(core.handle(line("Guild > [VIP] Steve: bye all"), now)),
        [chat_post(
            GUILD_CHANNEL,
            vec![embed("Steve", GRAY, &["bye all"])],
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

pub(super) fn guild_news(text: &str) -> Card {
    notification(text, GREEN)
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
