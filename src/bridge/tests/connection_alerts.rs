use super::*;

fn back_online(hypixel: &str, at: u64) -> Action {
    let facts = [("Hypixel", hypixel), ("Discord", "Connected")];
    bridge_alert(AlertKind::BackOnline, "Bridge is online", GREEN, &facts, at)
}

#[test]
fn a_start_posts_one_alert_for_both_sides() {
    let mut core = core_from(settings());
    let now = Instant::now();
    let alerts = |actions: Vec<Action>| -> Vec<Action> {
        actions
            .into_iter()
            .filter(|action| matches!(action, Action::Alert { .. }))
            .collect()
    };
    assert_eq!(alerts(core.handle(account_login("Steve_1"), now)), []);
    assert_eq!(
        alerts(core.handle(Event::Connected(Side::Minecraft), now)),
        []
    );
    assert_eq!(
        alerts(core.handle(Event::Connected(Side::Discord), now)),
        [back_online("Connected as Steve\\_1", 0)]
    );
}

// Each step comes one second after the one before it.
fn each_second<const N: usize>(steps: [(Event, Vec<Action>); N]) {
    let mut core = core_from(settings());
    let start = Instant::now();
    for (step, (event, expected)) in steps.into_iter().enumerate() {
        let now = start + Duration::from_secs(step as u64);
        assert_eq!(
            without_saves(without_sends(core.handle(event, now))),
            expected,
            "step {step}"
        );
    }
}

#[test]
fn a_start_does_not_say_online_while_hypixel_is_down_again() {
    each_second([
        (Event::Connected(Side::Minecraft), vec![]),
        (
            Event::Disconnected(Side::Minecraft),
            vec![disconnected_alert(None, 1)],
        ),
        (Event::Connected(Side::Discord), vec![]),
        (
            Event::Connected(Side::Minecraft),
            vec![
                back_online("Connected", 3),
                Action::SetReadiness(true),
                notice("-# 🟢\u{2002}Bridge is online."),
            ],
        ),
        (
            Event::Disconnected(Side::Minecraft),
            vec![
                disconnected_alert(None, 4),
                Action::SetReadiness(false),
                notice("-# ⚫\u{2002}Bridge is offline."),
            ],
        ),
        (
            Event::Connected(Side::Minecraft),
            vec![
                bridge_alert(
                    AlertKind::Connected,
                    "Connected to Hypixel",
                    GREEN,
                    &[("Offline", "<t:1700000004:T> to <t:1700000005:T>")],
                    5,
                ),
                Action::SetReadiness(true),
                notice("-# 🟢\u{2002}Bridge is online."),
            ],
        ),
    ]);
}

#[test]
fn a_start_does_not_say_online_while_discord_is_down_again() {
    each_second([
        (Event::Connected(Side::Discord), vec![]),
        (Event::Disconnected(Side::Discord), vec![]),
        (Event::Connected(Side::Minecraft), vec![]),
        (
            Event::Connected(Side::Discord),
            vec![
                back_online("Connected", 3),
                Action::SetReadiness(true),
                notice("-# 🟢\u{2002}Bridge is online."),
            ],
        ),
    ]);
}

#[test]
fn connection_changes_raise_alerts() {
    let mut core = core_from(settings());
    let now = Instant::now();
    let alerts = |actions: Vec<Action>| -> Vec<Action> {
        actions
            .into_iter()
            .filter(|action| matches!(action, Action::Alert { .. }))
            .collect()
    };
    let steps = [
        (Event::Connected(Side::Discord), vec![]),
        (Event::Connected(Side::Discord), vec![]),
        (
            Event::Connected(Side::Minecraft),
            vec![back_online("Connected", 0)],
        ),
        (
            Event::Problem("Hypixel closed the connection: You were kicked for spam.".into()),
            vec![problem_alert(
                "Hypixel closed the connection: You were kicked for spam.",
                0,
            )],
        ),
        (
            Event::Disconnected(Side::Minecraft),
            vec![disconnected_alert(None, 0)],
        ),
        (Event::Disconnected(Side::Minecraft), vec![]),
        (
            Event::Connected(Side::Minecraft),
            vec![bridge_alert(
                AlertKind::Connected,
                "Connected to Hypixel",
                GREEN,
                &[
                    ("Offline", "<t:1700000000:T> to <t:1700000000:T>"),
                    ("Failed tries", "1"),
                ],
                0,
            )],
        ),
        // Discord resumes most closed sessions within a second, so its alert waits.
        (Event::Disconnected(Side::Discord), vec![]),
    ];
    for (step, (event, expected)) in steps.into_iter().enumerate() {
        assert_eq!(alerts(core.handle(event, now)), expected, "step {step}");
    }
}

#[test]
fn a_discord_session_that_resumes_quickly_posts_no_alerts() {
    let mut core = core_from(settings());
    let start = Instant::now();
    let at = |seconds: u64| start + Duration::from_secs(seconds);
    let alerts = |actions: Vec<Action>| -> Vec<Action> {
        actions
            .into_iter()
            .filter(|action| matches!(action, Action::Alert { .. }))
            .collect()
    };
    let steps = [
        (Event::Connected(Side::Discord), 0, vec![]),
        (Event::Disconnected(Side::Discord), 10, vec![]),
        (Event::Tick, 39, vec![]),
        (Event::Connected(Side::Discord), 39, vec![]),
        (Event::Tick, 70, vec![]),
        (Event::Disconnected(Side::Discord), 100, vec![]),
        (Event::Tick, 129, vec![]),
        (
            Event::Tick,
            130,
            vec![bridge_alert(
                AlertKind::Disconnected,
                "Disconnected from Discord",
                RED,
                &[(
                    "Effect",
                    "Hybridge doesn't see messages, commands, and buttons on Discord.",
                )],
                130,
            )],
        ),
        (Event::Tick, 131, vec![]),
        (
            Event::Connected(Side::Discord),
            200,
            vec![bridge_alert(
                AlertKind::Connected,
                "Connected to Discord",
                GREEN,
                &[
                    ("Offline", "<t:1700000100:T> to <t:1700000200:T>"),
                    (
                        "Effect",
                        "Hybridge sees messages, commands, and buttons on Discord again.",
                    ),
                ],
                200,
            )],
        ),
    ];
    for (step, (event, seconds, expected)) in steps.into_iter().enumerate() {
        assert_eq!(
            alerts(core.handle(event, at(seconds))),
            expected,
            "step {step}"
        );
    }
}

#[test]
fn the_login_prompt_goes_only_to_the_log_channel() {
    let mut core = core_from(settings());
    assert_eq!(
        without_saves(core.handle(
            Event::LoginPrompt("https://www.microsoft.com/link?otc=ABCD1234".into()),
            Instant::now()
        )),
        [bridge_alert(
            AlertKind::LoginPrompt,
            "Login needed",
            YELLOW,
            &[
                ("Link", "https://www.microsoft.com/link?otc=ABCD1234"),
                (
                    "What to do",
                    "Open the link in a private browser window. Log in with the bridge account, not your own.",
                ),
            ],
            0,
        )]
    );
}

#[test]
fn a_closed_connection_alerts_and_a_final_reason_says_why_hybridge_stops_and_what_to_do() {
    let after_ban = Some((
        "The bridge account is banned.",
        "Run `/reconnect` after the ban ends.",
    ));
    let after_block = Some((
        "Hypixel blocked the bridge account.",
        "Run `/reconnect` after the block ends.",
    ));
    let cases = [
        ("You were kicked whilst connecting to lobby", None),
        ("You are permanently banned from this server!", after_ban),
        (
            "You are temporarily banned for 29d from this server!",
            after_ban,
        ),
        ("Your account has been blocked", after_block),
        ("Your account is temporarily blocked", after_block),
        (
            "You logged in from another location!",
            Some((
                "The bridge account logged in somewhere else, such as in another bridge.",
                "End the other login. Then run `/reconnect`.",
            )),
        ),
        (
            "This version of Minecraft is disabled on Hypixel",
            Some((
                "Hypixel does not accept the Minecraft version of this Hybridge release.",
                "Update Hybridge. Then restart it.",
            )),
        ),
    ];
    for (reason, stop) in cases {
        let (mut core, now) = ready_core();
        let mut expected = vec![bridge_alert(
            AlertKind::ConnectionClosed,
            "Hypixel closed the connection",
            RED,
            &[("Hypixel says", reason)],
            2,
        )];
        expected.extend(stop.map(|(why, to_do)| {
            bridge_alert(
                AlertKind::ReconnectsStopped,
                "Reconnecting stopped",
                RED,
                &[("Reason", why), ("What to do", to_do)],
                2,
            )
        }));
        assert_eq!(
            core.handle(Event::Closed(reason.into()), now),
            expected,
            "{reason}"
        );
    }
}

// The span of an alert names its kind, never its text.
#[test]
fn an_alert_names_its_kind() {
    let kinds = |actions: Vec<Action>| -> Vec<&'static str> {
        actions
            .into_iter()
            .filter_map(|action| match action {
                Action::Alert { kind, .. } => Some(kind.name()),
                _ => None,
            })
            .collect()
    };
    let mut core = core_from(settings());
    let now = Instant::now();
    core.handle(Event::Connected(Side::Minecraft), now);
    assert_eq!(
        kinds(core.handle(Event::Connected(Side::Discord), now)),
        ["back_online"]
    );
    let (mut core, now) = settled_core();
    core.handle(discord("Alice", "hi"), now);
    let reply = "You must be in a guild to use this command!";
    core.handle(line(reply), now);
    let later = now + Duration::from_secs(1);
    sends_over_time(&mut core, Vec::new(), later);
    assert_eq!(kinds(core.handle(line(reply), later)), ["outside_guild"]);
}

// A problem that needs a person logs at ERROR, one that heals or touches one action at WARN, and good news at INFO.
#[test]
fn each_alert_kind_logs_at_its_level() {
    let levels = [
        (AlertKind::AccountJoined, AlertLevel::Info),
        (AlertKind::ApiKeyRefused, AlertLevel::Error),
        (AlertKind::AutoRankUnknown, AlertLevel::Warn),
        (AlertKind::AutoRanksLeftOut, AlertLevel::Warn),
        (AlertKind::AutoRanksSkipped, AlertLevel::Warn),
        (AlertKind::AutoRanksUnchecked, AlertLevel::Warn),
        (AlertKind::BackOnline, AlertLevel::Info),
        (AlertKind::BackupFailed, AlertLevel::Error),
        (AlertKind::BackupWorks, AlertLevel::Info),
        (AlertKind::BanCheckFailed, AlertLevel::Warn),
        (AlertKind::BannedJoinKicked, AlertLevel::Info),
        (AlertKind::BannedJoinNotKicked, AlertLevel::Error),
        (AlertKind::BridgeStatus, AlertLevel::Info),
        (AlertKind::Connected, AlertLevel::Info),
        (AlertKind::ConnectionClosed, AlertLevel::Warn),
        (AlertKind::DailyLimit, AlertLevel::Warn),
        (AlertKind::DatabaseFailing, AlertLevel::Error),
        (AlertKind::DatabaseWorks, AlertLevel::Info),
        (AlertKind::Disconnected, AlertLevel::Warn),
        (AlertKind::GuildChatTurnedOn, AlertLevel::Info),
        (AlertKind::GuildMaster, AlertLevel::Error),
        (AlertKind::Invitation, AlertLevel::Info),
        (AlertKind::InvitationAccepted, AlertLevel::Info),
        (AlertKind::LinkMessageNotPosted, AlertLevel::Error),
        (AlertKind::LinkMessageWithoutId, AlertLevel::Warn),
        (AlertKind::LoggingOut, AlertLevel::Info),
        (AlertKind::LoginExpired, AlertLevel::Info),
        (AlertKind::LoginPrompt, AlertLevel::Warn),
        (AlertKind::MinecraftSilent, AlertLevel::Warn),
        (AlertKind::Muted, AlertLevel::Warn),
        (AlertKind::NewRelease, AlertLevel::Info),
        (AlertKind::OfferDmFailed, AlertLevel::Warn),
        (AlertKind::OfferInviteFailed, AlertLevel::Warn),
        (AlertKind::OtherGuild, AlertLevel::Error),
        (AlertKind::OutsideGuild, AlertLevel::Error),
        (AlertKind::PlayerHistoryFailing, AlertLevel::Error),
        (AlertKind::PlayerHistoryGrows, AlertLevel::Error),
        (AlertKind::PlayerHistoryOff, AlertLevel::Error),
        (AlertKind::PlayerHistoryShort, AlertLevel::Error),
        (AlertKind::Problem, AlertLevel::Error),
        (AlertKind::Reconnecting, AlertLevel::Info),
        (AlertKind::ReconnectsStopped, AlertLevel::Error),
        (AlertKind::RoleNotTaken, AlertLevel::Warn),
        (AlertKind::SignUpNotPosted, AlertLevel::Error),
        (AlertKind::SignUpWithoutId, AlertLevel::Warn),
        (AlertKind::Speaking, AlertLevel::Info),
        (AlertKind::Stopping, AlertLevel::Info),
        (AlertKind::UnexpectedStop, AlertLevel::Error),
        (AlertKind::WebhookRefused, AlertLevel::Error),
    ];
    let kinds: Vec<AlertKind> = levels.iter().map(|(kind, _)| *kind).collect();
    assert_eq!(kinds, AlertKind::ALL, "each kind has one row");
    for (kind, level) in levels {
        assert_eq!(kind.level(), level, "{}", kind.name());
    }
}
