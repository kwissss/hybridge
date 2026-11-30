use super::*;

#[test]
fn guild_activity_becomes_compact_embeds() {
    let cases = [
        (
            "Guild > Steve joined.",
            activity("Steve joined.", "Steve", GREEN),
        ),
        ("Guild > Steve left.", activity("Steve left.", "Steve", RED)),
        (
            "[VIP] Steve joined the guild!",
            activity("[VIP] Steve joined the guild!", "Steve", GREEN),
        ),
        (
            "[MVP+] Alex left the guild!",
            activity("[MVP+] Alex left the guild!", "Alex", RED),
        ),
        (
            "[VIP] Steve was kicked from the guild by [MVP++] Boss!",
            activity(
                "[VIP] Steve was kicked from the guild by [MVP++] Boss!",
                "Steve",
                RED,
            ),
        ),
        (
            "[VIP] Steve was promoted from Member to Officer",
            activity(
                "[VIP] Steve was promoted from Member to Officer",
                "Steve",
                GREEN,
            ),
        ),
        (
            "[VIP] Steve was demoted from Officer to Member",
            activity(
                "[VIP] Steve was demoted from Officer to Member",
                "Steve",
                RED,
            ),
        ),
        (
            "[MVP++] Boss has muted [VIP] Steve for 1h",
            activity("[MVP++] Boss has muted [VIP] Steve for 1h", "Steve", RED),
        ),
        (
            "[MVP++] Boss has unmuted [VIP] Steve",
            activity("[MVP++] Boss has unmuted [VIP] Steve", "Steve", GREEN),
        ),
        (
            "[MVP++] Boss has muted the guild chat for 30m",
            activity("[MVP++] Boss has muted the guild chat for 30m", "Boss", RED),
        ),
        (
            "[MVP++] Boss has unmuted the guild chat!",
            activity("[MVP++] Boss has unmuted the guild chat!", "Boss", GREEN),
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
            activity(
                "[MVP++] Boss gifted the MVP+ rank to Steve!",
                "Steve",
                GREEN,
            ),
        ),
        (
            "[MVP++] Boss gifted 30 Days of MVP++ to Steve!",
            activity(
                "[MVP++] Boss gifted 30 Days of MVP++ to Steve!",
                "Steve",
                GREEN,
            ),
        ),
    ];
    for (text, expected) in cases {
        let mut core = Core::new(settings());
        let actions: Vec<Action> = core
            .handle(line(text), Instant::now())
            .into_iter()
            .filter(|action| !matches!(action, Action::SaveMutes(_)))
            .collect();
        assert_eq!(
            actions,
            [embeds_to(GUILD_CHANNEL, vec![expected])],
            "{text}"
        );
    }
}

#[test]
fn guild_activity_follows_the_settings() {
    let activity_channel = NonZeroU64::new(77).unwrap();
    let mut core = Core::new(Settings {
        activity_channel: Some(activity_channel),
        ..settings()
    });
    assert_eq!(
        core.handle(line("Guild > Steve joined."), Instant::now()),
        [embeds_to(
            activity_channel,
            vec![activity("Steve joined.", "Steve", GREEN)]
        )]
    );
    let mut core = Core::new(Settings {
        activity_channel: None,
        ..settings()
    });
    assert_eq!(
        core.handle(line("Guild > Steve joined."), Instant::now()),
        []
    );
}

#[test]
fn guild_activity_comes_after_waiting_lines() {
    let mut core = Core::new(settings());
    let now = Instant::now();
    core.handle(line("Guild > [VIP] Steve: bye all"), now);
    assert_eq!(
        core.handle(line("Guild > Steve left."), now),
        [
            embeds_to(
                GUILD_CHANNEL,
                vec![embed(Some("VIP"), "Steve", GRAY, &["bye all"])]
            ),
            embeds_to(GUILD_CHANNEL, vec![activity("Steve left.", "Steve", RED)]),
        ]
    );
}

fn guild_news(text: &str) -> Embed {
    Embed {
        icon_url: None,
        ..activity(text, "", GREEN)
    }
}
