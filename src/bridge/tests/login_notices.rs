use super::auto_links::MOJANG_STEVE;
use super::*;

const FIRST: MessageRef = MessageRef {
    channel: GUILD_CHANNEL,
    message: NonZeroU64::new(2001).unwrap(),
};

const SECOND: MessageRef = MessageRef {
    channel: GUILD_CHANNEL,
    message: NonZeroU64::new(2002).unwrap(),
};

const MINUTE: Duration = Duration::from_secs(60);

fn members() -> Kept {
    seen_members(&[
        (STEVE, "Steve", 1_600_000_000),
        (ALEX, "Alex", 1_600_000_000),
    ])
}

fn latest() -> Settings {
    settings().with_login_notices(LoginNotices::Latest)
}

fn login_post(event: &str, color: u32) -> Action {
    login_post_of("Steve", event, color)
}

fn login_post_of(player: &str, event: &str, color: u32) -> Action {
    untagged_post(Post::Card {
        channel: GUILD_CHANNEL,
        card: login_card("", player, event, color),
    })
}

fn deleted(message: MessageRef) -> Action {
    Action::DeleteMessage { message }
}

#[test]
fn latest_deletes_the_players_previous_notice_from_the_last_hour() {
    let mut core = core_from((latest(), members()));
    let now = Instant::now();
    let login = without_saves(core.handle(line("Guild > Steve joined."), now));
    let answer = posted(&login, Some(FIRST));
    assert_eq!(untagged(login), [login_post("joined.", GREEN)]);
    assert_eq!(core.handle(answer, now), []);
    let logout = without_saves(core.handle(line("Guild > Steve left."), now + 59 * MINUTE));
    assert_eq!(untagged(logout), [login_post("left.", RED), deleted(FIRST)]);
}

#[test]
fn latest_keeps_a_notice_from_an_hour_ago_and_other_players_notices() {
    let mut core = core_from((latest(), members()));
    let now = Instant::now();
    let login = without_saves(core.handle(line("Guild > Steve joined."), now));
    core.handle(posted(&login, Some(FIRST)), now);
    let alex = without_saves(core.handle(line("Guild > Alex joined."), now));
    assert_eq!(untagged(alex), [login_post_of("Alex", "joined.", GREEN)]);
    let logout = without_saves(core.handle(line("Guild > Steve left."), now + 60 * MINUTE));
    assert_eq!(untagged(logout), [login_post("left.", RED)]);
}

#[test]
fn latest_deletes_a_previous_notice_once_discord_names_its_message() {
    let mut core = core_from((latest(), members()));
    let now = Instant::now();
    let login = without_saves(core.handle(line("Guild > Steve joined."), now));
    let logout = without_saves(core.handle(line("Guild > Steve left."), now + MINUTE));
    assert_eq!(core.handle(posted(&logout, Some(SECOND)), now + MINUTE), []);
    assert_eq!(
        core.handle(posted(&login, Some(FIRST)), now + MINUTE),
        [deleted(FIRST)]
    );
}

#[test]
fn latest_waits_for_the_uuid_of_an_unknown_player() {
    let mut core = core_from(latest());
    let now = Instant::now();
    let login = without_last_seen(after_the_wait(
        &mut core,
        line("Guild > Steve joined."),
        now,
    ));
    core.handle(posted(&login, Some(FIRST)), now);
    let logout = without_last_seen(core.handle(line("Guild > Steve left."), now + MINUTE));
    assert_eq!(logout, []);
    let answer = fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE);
    assert_eq!(
        untagged(without_saves(core.handle(answer, now + MINUTE))),
        [login_post("left.", RED), deleted(FIRST)]
    );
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
        [card_to(GUILD_CHANNEL, notification(promoted, GREEN))]
    );
}

#[test]
fn latest_keeps_every_notice_of_a_player_whom_mojang_cannot_name() {
    let mut core = core_from(latest());
    let now = Instant::now();
    let login = without_saves(core.handle(line("Guild > Steve joined."), now));
    assert_eq!(login, [Action::Fetch(Fetch::UuidOfName("steve".into()))]);
    let login = core.handle(no_player("steve"), now);
    core.handle(posted(&login, Some(FIRST)), now);
    core.handle(line("Guild > Steve left."), now + MINUTE);
    assert_eq!(
        untagged(without_saves(core.handle(no_player("steve"), now + MINUTE))),
        [login_post("left.", RED)]
    );
}
