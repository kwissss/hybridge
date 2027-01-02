use super::logout::admin_slash;
use super::moderation::{press, submit};
use super::*;

const REFUSED: &str = "**Connection to Hypixel failed**\n**Error** · Connection refused";
const FULL: &str = "**Hypixel closed the connection**\n**Hypixel says** · The server is full!";
const DISCONNECTED: &str = "**Disconnected from Hypixel**\n**Account** · Steve\\_1";
const LOGIN_FAILED: &str =
    "**Problem with the bridge**\n**Error** · The Minecraft login failed: timed out";
const BANNED: &str = "You are temporarily banned for 29d from this server!";

fn connect_failed() -> Event {
    Event::ConnectFailed("Connection refused".into())
}

fn login_failed(saved_login: bool) -> Event {
    Event::LoginFailed {
        problem: "The Minecraft login failed: timed out".into(),
        saved_login,
    }
}

const LOST: Event = Event::Disconnected(Side::Minecraft);

const CONNECTED: Event = Event::Connected(Side::Minecraft);

// The header without its icon, and the facts. The small line has only the time.
fn texts(actions: &[Action]) -> Vec<String> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::Alert { card, .. } => {
                let text = card.sections[..card.sections.len() - 1].join("\n");
                Some(text.split_once(GAP).expect("an icon").1.into())
            }
            _ => None,
        })
        .collect()
}

// The alert about the new connection of an outage that took no time.
fn connected(failed_tries: u32) -> String {
    let text = "**Connected to Hypixel**\n**Account** · Steve\\_1\n**Offline** · <t:1700000002:T> to <t:1700000002:T>";
    match failed_tries {
        0 => text.into(),
        tries => format!("{text}\n**Failed tries** · {tries}"),
    }
}

// The texts of the alerts after these events.
fn alerts(core: &mut Core, now: Instant, events: impl IntoIterator<Item = Event>) -> Vec<String> {
    events
        .into_iter()
        .flat_map(|event| texts(&core.handle(event, now)))
        .collect()
}

// Hypixel closes a try before the bridge gets in.
fn full() -> [Event; 2] {
    [Event::Closed("The server is full!".into()), LOST]
}

// The bridge was in the game as Steve_1, and the connection ended.
fn outage() -> (Core, Instant) {
    let (mut core, now) = ready_core();
    core.handle(account_login("Steve_1"), now);
    assert_eq!(alerts(&mut core, now, [LOST]), [DISCONNECTED]);
    (core, now)
}

#[test]
fn ten_equal_failures_with_another_in_between_give_two_alerts_and_a_count_at_the_end() {
    let (mut core, now) = outage();
    let events = (0..5)
        .map(|_| connect_failed())
        .chain(full())
        .chain((0..5).map(|_| connect_failed()));
    assert_eq!(alerts(&mut core, now, events), [REFUSED, FULL]);
    assert_eq!(alerts(&mut core, now, [CONNECTED]), [connected(11)]);
    // The next outage starts again.
    assert_eq!(
        alerts(&mut core, now, [LOST, connect_failed(), CONNECTED]),
        [DISCONNECTED, REFUSED, &connected(1)]
    );
    assert_eq!(
        alerts(&mut core, now, [LOST, CONNECTED]),
        [DISCONNECTED, &connected(0)]
    );
}

#[test]
fn each_way_to_fail_counts_once() {
    let cases = [
        ("a failed connect", vec![connect_failed()]),
        ("a failed login", vec![login_failed(true)]),
        ("a closed connection with a reason", full().into()),
        ("a closed connection without a reason", vec![LOST]),
    ];
    for (case, events) in cases {
        let (mut core, now) = outage();
        alerts(&mut core, now, events);
        assert_eq!(
            alerts(&mut core, now, [CONNECTED]),
            [connected(1)],
            "{case}"
        );
    }
}

#[test]
fn a_failed_login_posts_once_and_still_answers_each_admin() {
    let (mut core, now) = outage();
    assert_eq!(
        alerts(
            &mut core,
            now,
            [login_failed(false), connect_failed(), login_failed(false)]
        ),
        [LOGIN_FAILED, REFUSED]
    );
    core.handle(
        Event::LoginPrompt("https://www.microsoft.com/link?otc=ABCD1234".into()),
        now,
    );
    panel::open(&mut core, now);
    core.handle(panel::panel_press("login:account", &[], "b1"), now);
    let again = core.handle(login_failed(false), now);
    assert_eq!(texts(&again), [""; 0]);
    let card = answer(
        "Microsoft login",
        "The login failed. Press Log in again to get a new code.",
        RED,
    );
    assert!(
        again.iter().any(
            |action| matches!(action, Action::EditResponse { card: edited, .. } if *edited == card)
        ),
        "{again:?}"
    );
}

// The text of a session that was in the game does not keep a failed try quiet.
#[test]
fn the_first_failure_after_a_lost_session_posts() {
    let (mut core, now) = ready_core();
    core.handle(account_login("Steve_1"), now);
    assert_eq!(alerts(&mut core, now, full()), [FULL, DISCONNECTED]);
    assert_eq!(alerts(&mut core, now, full()), [FULL]);
    assert_eq!(alerts(&mut core, now, full()), [""; 0]);
    assert_eq!(alerts(&mut core, now, [CONNECTED]), [connected(2)]);
}

#[test]
fn a_session_that_is_closed_at_once_posts_its_alerts_each_time() {
    let (mut core, now) = outage();
    for _ in 0..2 {
        assert_eq!(
            alerts(&mut core, now, [CONNECTED].into_iter().chain(full())),
            [&connected(0), FULL, DISCONNECTED]
        );
    }
}

#[test]
fn both_alerts_of_a_stop_reason_post_each_time() {
    let (mut core, now) = outage();
    let banned = [
        "**Hypixel closed the connection**\n**Hypixel says** · You are temporarily banned for 29d from this server!",
        "**Reconnecting stopped**\n**Reason** · The bridge account is banned.\n**What to do** · Run `/reconnect` after the ban ends.",
    ];
    for _ in 0..2 {
        assert_eq!(
            alerts(&mut core, now, [Event::Closed(BANNED.into()), LOST]),
            banned
        );
        core.handle(
            admin_slash("reconnect", "t1"),
            now + Duration::from_secs(60),
        );
    }
}

// The hourly refresh of the token is no try to connect.
#[test]
fn another_problem_posts_each_time_and_does_not_count() {
    let (mut core, now) = outage();
    let problem = || Event::Problem("Cannot refresh the cached Microsoft token.".into());
    assert_eq!(
        alerts(&mut core, now, [problem(), problem()]),
        ["**Problem with the bridge**\n**Error** · Cannot refresh the cached Microsoft token."; 2]
    );
    assert_eq!(alerts(&mut core, now, [CONNECTED]), [connected(0)]);
}

#[test]
fn a_logout_during_an_outage_starts_the_count_and_the_alerts_again() {
    let (mut core, now) = outage();
    alerts(&mut core, now, [connect_failed(), connect_failed()]);
    core.handle(admin_slash("logout", "t1"), now);
    core.handle(press("confirm:600", "b1"), now);
    let submitted = core.handle(submit("Steve_1"), now);
    assert!(
        submitted.contains(&Action::Logout(Logout::Account)),
        "{submitted:?}"
    );
    // The adapter confirms the logout, and that is no failed try.
    assert_eq!(alerts(&mut core, now, [LOST]), [""; 0]);
    core.handle(
        Event::LoginPrompt("https://www.microsoft.com/link?otc=ABCD1234".into()),
        now,
    );
    core.handle(account_login("Steve_1"), now);
    assert_eq!(
        alerts(&mut core, now, [connect_failed(), CONNECTED]),
        [REFUSED, &connected(1)]
    );
}

// The client reports the end of its connection, and the adapter then confirms the logout.
#[test]
fn a_logout_in_the_game_is_no_failed_try() {
    let (mut core, now) = ready_core();
    core.handle(account_login("Steve_1"), now);
    core.handle(admin_slash("logout", "t1"), now);
    core.handle(press("confirm:600", "b1"), now);
    core.handle(submit("Steve_1"), now);
    core.handle(LOST, now);
    core.handle(LOST, now);
    core.handle(
        Event::LoginPrompt("https://www.microsoft.com/link?otc=ABCD1234".into()),
        now,
    );
    core.handle(account_login("Steve_1"), now);
    assert_eq!(alerts(&mut core, now, [CONNECTED]), [connected(0)]);
}

#[test]
fn a_removed_saved_login_starts_the_count_and_the_alerts_again() {
    let mut core = core_from(settings());
    let now = Instant::now();
    alerts(&mut core, now, [Event::Connected(Side::Discord)]);
    let failed = format!(
        "{LOGIN_FAILED}\n**What to do** · If you used the wrong account, run `/logout` to get a new link."
    );
    assert_eq!(
        alerts(&mut core, now, [login_failed(true), login_failed(true)]),
        [failed.as_str()]
    );
    core.handle(admin_slash("logout", "t1"), now);
    let removed = core.handle(press("confirm:600", "b1"), now);
    assert!(
        removed.contains(&Action::Logout(Logout::SavedLogin)),
        "{removed:?}"
    );
    assert_eq!(
        alerts(&mut core, now, [login_failed(true)]),
        [failed.as_str()]
    );
}

#[test]
fn an_outage_from_the_start_ends_with_the_same_alert_as_a_start() {
    let mut core = core_from(settings());
    let now = Instant::now();
    alerts(&mut core, now, [Event::Connected(Side::Discord)]);
    assert_eq!(
        alerts(&mut core, now, [connect_failed(), connect_failed()]),
        [REFUSED]
    );
    core.handle(account_login("Steve_1"), now);
    assert_eq!(
        alerts(&mut core, now, [CONNECTED]),
        ["**Bridge is online**\n**Hypixel** · Connected as Steve\\_1\n**Discord** · Connected"]
    );
}

#[test]
fn a_failure_that_nobody_saw_posts_once_the_log_channel_works() {
    let (mut core, now) = outage();
    let log_channel = |works| {
        bot_access(BotAccess {
            channels: HashMap::from([(LOG_CHANNEL, works)]),
            ..BotAccess::default()
        })
    };
    let posted = |core: &mut Core| -> Vec<Option<NonZeroU64>> {
        core.handle(connect_failed(), now)
            .into_iter()
            .filter_map(|action| match action {
                Action::Alert { channel, .. } => Some(channel),
                _ => None,
            })
            .collect()
    };
    core.handle(log_channel(false), now);
    assert_eq!(posted(&mut core), [None]);
    core.handle(log_channel(true), now);
    assert_eq!(posted(&mut core), [Some(LOG_CHANNEL)]);
    assert_eq!(posted(&mut core), []);
}

#[test]
fn a_reconnect_to_discord_posts_no_failure_again() {
    let (mut core, now) = outage();
    assert_eq!(alerts(&mut core, now, [connect_failed()]), [REFUSED]);
    core.handle(Event::Disconnected(Side::Discord), now);
    core.handle(Event::Connected(Side::Discord), now);
    let events = (0..3).map(|_| connect_failed());
    assert_eq!(alerts(&mut core, now, events), [""; 0]);
}

// Also when another failure has the same error.
#[test]
fn a_lost_alert_lets_only_its_own_kind_of_failure_post_again() {
    let error = || String::from("timed out");
    let failures = || {
        let login = |saved_login| Event::LoginFailed {
            problem: error(),
            saved_login,
        };
        [
            Event::ConnectFailed(error()),
            Event::Closed(error()),
            login(false),
            login(true),
            Event::TokenUnread(error()),
        ]
    };
    let posted = |core: &mut Core, now| -> Vec<FailedTry> {
        (failures().into_iter())
            .flat_map(|event| core.handle(event, now))
            .filter_map(|action| match action {
                Action::Alert { failed_try, .. } => failed_try,
                _ => None,
            })
            .collect()
    };
    let (mut core, now) = outage();
    let tries = posted(&mut core, now);
    assert_eq!(tries.len(), failures().len());
    assert_eq!(posted(&mut core, now), []);
    for failed in tries {
        core.handle(Event::AlertLost(failed.clone()), now);
        assert_eq!(posted(&mut core, now), [failed]);
    }
}

#[test]
fn a_failure_whose_post_was_lost_posts_again() {
    let (mut core, now) = outage();
    let tries = || [connect_failed()].into_iter().chain(full());
    assert_eq!(alerts(&mut core, now, tries()), [REFUSED, FULL]);
    for _ in 0..2 {
        core.handle(
            Event::AlertLost(FailedTry::Connect("Connection refused".into())),
            now,
        );
        let events = tries().chain(tries());
        assert_eq!(alerts(&mut core, now, events), [REFUSED]);
    }
}
