use super::*;

fn back_online(text: &str) -> Action {
    Action::Alert {
        tag: None,
        channel: Some(LOG_CHANNEL),
        kind: AlertKind::BackOnline,
        role: None,
        card: titled("Back online", text, GREEN, &[]),
    }
}

#[test]
fn a_start_posts_one_back_online_alert_for_both_sides() {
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
        [back_online("🟢 Discord\n🟢 Hypixel: Steve\\_1")]
    );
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
            vec![back_online("🟢 Discord\n🟢 Hypixel")],
        ),
        (
            Event::Problem("Hypixel closed the connection: You were kicked for spam.".into()),
            vec![alert(
                AlertKind::Problem,
                "Hypixel closed the connection: You were kicked for spam.",
                RED,
            )],
        ),
        (
            Event::Disconnected(Side::Minecraft),
            vec![alert(
                AlertKind::Disconnected,
                "Disconnected from Hypixel.",
                RED,
            )],
        ),
        (Event::Disconnected(Side::Minecraft), vec![]),
        (
            Event::Connected(Side::Minecraft),
            vec![alert(
                AlertKind::Connected,
                "Connected to Hypixel after 1 failed try.",
                GREEN,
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
            vec![alert(
                AlertKind::Disconnected,
                "Disconnected from Discord.",
                RED,
            )],
        ),
        (Event::Tick, 131, vec![]),
        (
            Event::Connected(Side::Discord),
            200,
            vec![alert(AlertKind::Connected, "Connected to Discord.", GREEN)],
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
        [Action::Alert {
            tag: None,
            channel: Some(LOG_CHANNEL),
            kind: AlertKind::LoginPrompt,
            role: None,
            card: titled(
                "Microsoft login",
                "Open https://www.microsoft.com/link?otc=ABCD1234 in a private browser window, and log in with the bridge account, not your own.",
                YELLOW,
                &[]
            ),
        }]
    );
}

#[test]
fn a_closed_connection_alerts_and_a_final_reason_says_that_hybridge_stops() {
    let cases = [
        ("You were kicked whilst connecting to lobby", None),
        (
            "You are temporarily banned for 29d from this server!",
            Some(
                "The bridge account is banned, so Hybridge stops reconnecting. Use /reconnect after the ban ends.",
            ),
        ),
        (
            "Your account has been blocked",
            Some(
                "Hypixel blocked the bridge account, so Hybridge stops reconnecting. Use /reconnect after the block ends.",
            ),
        ),
        (
            "You logged in from another location!",
            Some(
                "The bridge account logged in somewhere else, such as in another bridge, so Hybridge stops reconnecting. End the other login, then use /reconnect.",
            ),
        ),
    ];
    for (reason, stop) in cases {
        let (mut core, now) = ready_core();
        let mut expected = vec![alert(
            AlertKind::ConnectionClosed,
            &format!("Hypixel closed the connection: {reason}"),
            RED,
        )];
        expected.extend(stop.map(|text| alert(AlertKind::ReconnectsStopped, text, RED)));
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
