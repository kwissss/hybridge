use super::*;

fn members() -> Kept {
    seen_members(&[
        (STEVE, "Steve", 1_600_000_000),
        (ALEX, "Alex", 1_600_000_000),
    ])
}

#[test]
fn on_keeps_every_notice() {
    let mut core = core_from((settings().with_login_notices(LoginNotices::On), members()));
    let now = Instant::now();
    for (event, color) in [("joined.", GREEN), ("left.", RED)] {
        assert_eq!(
            without_saves(core.handle(line(&format!("Guild > Steve {event}")), now)),
            [card_to(
                GUILD_CHANNEL,
                login_card("", "Steve", event, color)
            )],
            "{event}"
        );
    }
}

#[test]
fn off_posts_no_login_notices_and_other_guild_notifications_still_post() {
    let mut core = core_from((settings().with_login_notices(LoginNotices::Off), members()));
    let now = Instant::now();
    for text in ["Guild > Steve joined.", "Guild > Steve left."] {
        assert_eq!(without_saves(core.handle(line(text), now)), [], "{text}");
    }
    let promoted = "[VIP] Steve was promoted from Member to Officer";
    assert_eq!(
        without_saves(core.handle(line(promoted), now)),
        [card_to(
            GUILD_CHANNEL,
            guild_notifications::notification_text(
                "**[VIP] Steve** was promoted from Member to Officer",
                GREEN
            )
        )]
    );
}
