use super::*;

#[test]
fn reconnect_forces_a_new_session() {
    let (mut core, now) = ready_core();
    assert_eq!(
        core.handle(slash_with_roles("reconnect", 7, "t1", &[ADMIN_ROLE]), now),
        [
            reply(
                "t1",
                answer("Reconnect", "Reconnecting to Hypixel.", GREEN),
                false
            ),
            Action::ReconnectMinecraft,
        ]
    );
}

#[test]
fn a_forced_reconnect_tells_members() {
    let (mut core, now) = ready_core();
    core.handle(slash_with_roles("reconnect", 7, "t1", &[ADMIN_ROLE]), now);
    assert_eq!(
        core.handle(Event::Disconnected(Side::Minecraft), now),
        [
            alert(
                AlertKind::Reconnecting,
                "Reconnecting to Hypixel after /reconnect.",
                YELLOW
            ),
            Action::SetReadiness(false),
            notice("-# ⚠️\u{2002}Bridge is reconnecting."),
        ]
    );
    assert_eq!(
        without_alerts(core.handle(Event::Connected(Side::Minecraft), now)),
        [
            Action::SetReadiness(true),
            notice("-# 🟢\u{2002}Bridge is online."),
            limbo(),
        ]
    );
    assert_eq!(
        without_alerts(core.handle(Event::Disconnected(Side::Minecraft), now)),
        [
            Action::SetReadiness(false),
            notice("-# ⚫\u{2002}Bridge is offline."),
        ]
    );
}

#[test]
fn a_reconnect_that_takes_too_long_becomes_an_outage() {
    let (mut core, now) = ready_core();
    let at = |s| now + Duration::from_secs(s);
    core.handle(slash_with_roles("reconnect", 7, "t1", &[ADMIN_ROLE]), now);
    core.handle(Event::Disconnected(Side::Minecraft), now);
    core.handle(Event::Disconnected(Side::Discord), at(10));
    core.handle(Event::Connected(Side::Discord), at(20));
    assert_eq!(without_alerts(core.handle(Event::Tick, at(59))), []);
    assert_eq!(
        without_alerts(core.handle(Event::Tick, at(60))),
        [notice("-# ⚫\u{2002}Bridge is offline.")]
    );
    assert_eq!(without_alerts(core.handle(Event::Tick, at(61))), []);
}

#[test]
fn reconnect_while_hypixel_is_down() {
    let mut core = core_from(settings());
    let now = Instant::now();
    core.handle(Event::Connected(Side::Discord), now);
    assert_eq!(
        core.handle(slash_with_roles("reconnect", 7, "t1", &[ADMIN_ROLE]), now),
        [reply(
            "t1",
            answer(
                "Reconnect",
                "The bridge is already reconnecting to Hypixel.",
                GREEN
            ),
            false
        )]
    );
}

#[test]
fn reconnect_after_a_stop_reason_starts_a_new_session() {
    let (mut core, now) = ready_core();
    let at = |seconds| now + Duration::from_secs(seconds);
    let mut reconnect = |event: Option<&str>, seconds| {
        if let Some(reason) = event {
            core.handle(Event::Closed(reason.into()), at(seconds));
            core.handle(Event::Disconnected(Side::Minecraft), at(seconds));
        }
        core.handle(
            slash_with_roles("reconnect", 7, "t1", &[ADMIN_ROLE]),
            at(seconds),
        )
    };
    let answered = |text| reply("t1", answer("Reconnect", text, GREEN), false);
    let started = [
        answered("Starting a new Minecraft session."),
        Action::StartMinecraft,
    ];
    let reason = "You logged in from another location!";
    assert_eq!(reconnect(Some(reason), 0), started);
    assert_eq!(
        reconnect(None, 20),
        [answered("The bridge is already reconnecting to Hypixel.")]
    );
    // The same reason stops the new session too.
    assert_eq!(reconnect(Some(reason), 40), started);
    // After any other reason, the bridge reconnects by itself.
    assert_eq!(
        reconnect(Some("You were kicked whilst connecting to lobby"), 60),
        [answered("The bridge is already reconnecting to Hypixel.")]
    );
}

const TRYING: &str = "Trying to connect to Hypixel now.";
const ALREADY: &str = "The bridge is already reconnecting to Hypixel.";

// The answer to an admin's /reconnect. Another admin has a cooldown of their own.
fn reconnect_of(core: &mut Core, admin: u64, now: Instant) -> Vec<Action> {
    core.handle(
        slash_with_roles("reconnect", admin, "t1", &[ADMIN_ROLE]),
        now,
    )
}

fn answered(text: &str) -> Action {
    reply("t1", answer("Reconnect", text, GREEN), false)
}

// The connection to Hypixel ended, and the bridge waits for its next try.
fn waiting() -> (Core, Instant) {
    let (mut core, now) = ready_core();
    core.handle(Event::Disconnected(Side::Minecraft), now);
    core.handle(Event::WaitStarted, now);
    (core, now)
}

#[test]
fn reconnect_during_a_wait_tries_at_once() {
    let (mut core, now) = waiting();
    assert_eq!(
        reconnect_of(&mut core, 7, now),
        [answered(TRYING), Action::TryNow]
    );
}

#[test]
fn a_second_admin_right_after_the_first_starts_nothing() {
    let (mut core, now) = waiting();
    reconnect_of(&mut core, 7, now);
    assert_eq!(reconnect_of(&mut core, 8, now), [answered(ALREADY)]);
    // The try failed too, so the bridge waits again.
    core.handle(Event::TryStarted, now);
    core.handle(Event::WaitStarted, now);
    assert_eq!(
        reconnect_of(&mut core, 9, now),
        [answered(TRYING), Action::TryNow]
    );
}

#[test]
fn reconnect_during_a_try_starts_nothing() {
    let (mut core, now) = waiting();
    core.handle(Event::TryStarted, now);
    assert_eq!(reconnect_of(&mut core, 7, now), [answered(ALREADY)]);
}

// Whoever opens the link ends the wait for the login, so a new try would only throw the code away.
#[test]
fn reconnect_with_an_open_login_link_says_that_no_account_is_logged_in() {
    let mut core = core_from(settings());
    let now = Instant::now();
    core.handle(Event::Connected(Side::Discord), now);
    core.handle(Event::TryStarted, now);
    core.handle(
        Event::LoginPrompt("https://www.microsoft.com/link?otc=ABCD1234".into()),
        now,
    );
    assert_eq!(
        reconnect_of(&mut core, 7, now),
        [reply(
            "t1",
            answer(
                "Reconnect",
                "No bridge account is logged in. Press Log in on /config once it shows.",
                RED
            ),
            false
        )]
    );
    // The login worked, but Hypixel is down.
    core.handle(account_login("Bridgy"), now);
    core.handle(Event::WaitStarted, now);
    assert_eq!(
        reconnect_of(&mut core, 8, now),
        [answered(TRYING), Action::TryNow]
    );
}

#[test]
fn reconnect_after_a_stop_reason_starts_a_session_also_after_a_wait() {
    let (mut core, now) = waiting();
    core.handle(Event::TryStarted, now);
    core.handle(
        Event::Closed("You are temporarily banned for 29d from this server!".into()),
        now,
    );
    core.handle(Event::Disconnected(Side::Minecraft), now);
    assert_eq!(
        reconnect_of(&mut core, 7, now),
        [
            answered("Starting a new Minecraft session."),
            Action::StartMinecraft
        ]
    );
    assert_eq!(reconnect_of(&mut core, 8, now), [answered(ALREADY)]);
}

// The logout ends the wait and starts a login, and the client can take seconds to stop.
#[test]
fn reconnect_after_a_logout_during_a_wait_starts_nothing() {
    use super::logout::admin_slash;
    use super::moderation::{press, submit};
    let (mut core, now) = waiting();
    core.handle(account_login("Bridgy"), now);
    core.handle(admin_slash("logout", "t2"), now);
    core.handle(press("confirm:600", "b1"), now);
    core.handle(submit("Bridgy"), now);
    assert_eq!(reconnect_of(&mut core, 8, now), [answered(ALREADY)]);

    // The same after a failed login, when only the saved login is there to remove.
    let mut core = core_from(settings());
    core.handle(Event::Connected(Side::Discord), now);
    core.handle(
        Event::LoginFailed {
            problem: "The Minecraft login failed".into(),
            saved_login: true,
        },
        now,
    );
    core.handle(Event::WaitStarted, now);
    core.handle(admin_slash("logout", "t2"), now);
    let removed = core.handle(press("confirm:600", "b1"), now);
    assert_eq!(
        removed.last(),
        Some(&Action::Logout(Logout::SavedLogin)),
        "{removed:?}"
    );
    assert_eq!(reconnect_of(&mut core, 8, now), [answered(ALREADY)]);
}

#[test]
fn a_line_goes_out_before_a_later_notice() {
    let (mut core, now) = connected_core();
    core.handle(Event::Connected(Side::Discord), now);
    let steve = chat_post(
        GUILD_CHANNEL,
        said_card("Steve", GRAY, &["bye"]),
        Chat::Guild,
        1,
    );
    assert_eq!(
        untagged(without_last_seen(
            core.handle(line("Guild > [VIP] Steve: bye"), now)
        )),
        [steve]
    );
    assert_eq!(
        without_alerts(core.handle(Event::Disconnected(Side::Minecraft), now)),
        [
            Action::SetReadiness(false),
            notice("-# ⚫\u{2002}Bridge is offline."),
        ]
    );
}

#[test]
fn a_shutdown_has_no_lines_left_to_post() {
    let (mut core, now) = connected_core();
    core.handle(Event::Connected(Side::Discord), now);
    assert_eq!(
        untagged(without_last_seen(
            core.handle(line("Guild > [VIP] Steve: last words"), now)
        )),
        [chat_post(
            GUILD_CHANNEL,
            said_card("Steve", GRAY, &["last words"]),
            Chat::Guild,
            1
        )]
    );
    assert_eq!(
        without_saves(core.handle(Event::ShuttingDown(StopReason::Sigterm), now)),
        [
            alert(AlertKind::Stopping, "Hybridge is stopping.", RED),
            notice("-# ⚫\u{2002}Bridge is offline."),
        ]
    );
}

#[test]
fn bridge_account_goes_to_limbo_on_connect() {
    let mut core = core_from(settings());
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let steps = [
        (Event::Connected(Side::Minecraft), 0, vec![limbo()]),
        (Event::Connected(Side::Minecraft), 2000, vec![online_line()]),
        (Event::Disconnected(Side::Minecraft), 3000, vec![]),
        (Event::Connected(Side::Minecraft), 4000, vec![limbo()]),
    ];
    for (step, (event, ms, expected)) in steps.into_iter().enumerate() {
        assert_eq!(
            without_saves(without_alerts(core.handle(event, at(ms)))),
            expected,
            "step {step}"
        );
    }
}

#[test]
fn each_login_sends_the_online_line_after_limbo() {
    let mut core = core_from(settings());
    let start = Instant::now();
    assert_eq!(
        sends(core.handle(Event::Connected(Side::Minecraft), start)),
        [limbo()]
    );
    assert_eq!(
        sends(core.handle(Event::Tick, start + Duration::from_secs(2))),
        [online_line()]
    );
}

// Only the member list shows whether the bridge account is in a guild, so of the answers to the
// online line only a mute sets a state.
#[test]
fn of_the_answers_to_the_online_line_only_a_mute_sets_the_account_state() {
    let echo = "Guild > [VIP+] TIDEWATERRRRRRRR [GM]: Bridge is online.";
    let cases = [
        ("echo", echo, None),
        ("repeat after a quick restart", REPEAT, None),
        (
            "mute",
            "Your mute will expire in 6d 23h 59m",
            Some(AccountState::Muted),
        ),
        (
            "outside a guild",
            "You must be in a guild to use this command!",
            None,
        ),
    ];
    for (name, reply, state) in cases {
        let mut core = core_from(settings());
        let start = Instant::now();
        core.handle(account_login("TIDEWATERRRRRRRR"), start);
        core.handle(Event::Connected(Side::Minecraft), start);
        core.handle(Event::Tick, start + Duration::from_secs(2));
        let actions = core.handle(line(reply), start + Duration::from_secs(2));
        let set: Vec<&Action> = actions
            .iter()
            .filter(|action| matches!(action, Action::SetAccountState(_)))
            .collect();
        assert_eq!(
            set,
            state
                .map(Action::SetAccountState)
                .iter()
                .collect::<Vec<_>>(),
            "{name}"
        );
    }
}

#[test]
fn shutdown_announces_offline_while_ready() {
    let (mut core, now) = connected_core();
    core.handle(Event::Connected(Side::Discord), now);
    assert_eq!(
        without_saves(core.handle(Event::ShuttingDown(StopReason::Sigterm), now)),
        [
            alert(AlertKind::Stopping, "Hybridge is stopping.", RED),
            notice("-# ⚫\u{2002}Bridge is offline.")
        ]
    );
    let (mut core, now) = connected_core();
    assert_eq!(
        without_saves(core.handle(Event::ShuttingDown(StopReason::Sigterm), now)),
        [alert(AlertKind::Stopping, "Hybridge is stopping.", RED)]
    );
}

#[test]
fn shutdown_marks_queued_messages_as_not_sent() {
    let (mut core, now) = connected_core();
    let two = NonZeroU64::new(2).unwrap();
    core.handle(discord_with_id(1, "one"), now);
    core.handle(discord_with_id(2, "two"), now);
    assert_eq!(
        without_saves(core.handle(Event::ShuttingDown(StopReason::Sigterm), now)),
        [
            alert(AlertKind::Stopping, "Hybridge is stopping.", RED),
            rejected(two),
            lost(two, LostReason::Stopping)
        ]
    );
}

#[test]
fn readiness_needs_both_connections() {
    let mut core = core_from(settings());
    let start = Instant::now();
    let steps = [
        (Event::Connected(Side::Minecraft), vec![]),
        (
            Event::Connected(Side::Discord),
            vec![
                Action::SetReadiness(true),
                notice("-# 🟢\u{2002}Bridge is online."),
            ],
        ),
        (Event::Connected(Side::Discord), vec![]),
        (
            Event::Disconnected(Side::Minecraft),
            vec![
                Action::SetReadiness(false),
                notice("-# ⚫\u{2002}Bridge is offline."),
            ],
        ),
        (Event::Disconnected(Side::Discord), vec![]),
        (Event::Connected(Side::Minecraft), vec![]),
        (
            Event::Connected(Side::Discord),
            vec![
                Action::SetReadiness(true),
                notice("-# 🟢\u{2002}Bridge is online."),
            ],
        ),
        (
            Event::Disconnected(Side::Discord),
            vec![Action::SetReadiness(false)],
        ),
    ];
    for (step, (event, expected)) in steps.into_iter().enumerate() {
        let now = start + Duration::from_secs(step as u64);
        assert_eq!(
            without_saves(without_sends(without_alerts(core.handle(event, now)))),
            expected,
            "step {step}"
        );
    }
}

#[test]
fn a_quick_discord_resume_posts_no_notice_for_members() {
    let mut core = core_from(settings());
    let start = Instant::now();
    let at = |seconds: u64| start + Duration::from_secs(seconds);
    core.handle(Event::Connected(Side::Discord), at(0));
    core.handle(Event::Connected(Side::Minecraft), at(0));
    core.handle(Event::Disconnected(Side::Discord), at(10));
    assert_eq!(
        without_sends(without_alerts(
            core.handle(Event::Connected(Side::Discord), at(11))
        )),
        [Action::SetReadiness(true)]
    );
    core.handle(Event::Disconnected(Side::Discord), at(100));
    core.handle(Event::Tick, at(130));
    assert_eq!(
        without_sends(without_alerts(
            core.handle(Event::Connected(Side::Discord), at(140))
        )),
        [
            Action::SetReadiness(true),
            notice("-# 🟢\u{2002}Bridge is online."),
        ]
    );
}
