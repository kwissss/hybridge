use super::*;

type Step = (Event, u64, Vec<Action>);

// What decides about a silent connection: the alerts, the reconnects, and the stops.
fn decisions(actions: Vec<Action>) -> Vec<Action> {
    actions
        .into_iter()
        .filter(|action| {
            matches!(
                action,
                Action::Alert { .. } | Action::ReconnectMinecraft | Action::Stop(_)
            )
        })
        .collect()
}

fn silence(at: u64) -> Vec<Action> {
    vec![
        bridge_alert(
            AlertKind::MinecraftSilent,
            "Hypixel stopped answering",
            RED,
            &[("Effect", "Hybridge is reconnecting to Hypixel.")],
            at,
        ),
        Action::ReconnectMinecraft,
    ]
}

// Both sides connect at second 0, and the steps count their seconds from there.
fn run(keepalive_at_start: bool, steps: Vec<Step>) {
    let start = Instant::now();
    let mut core = core_from(settings());
    core.handle(Event::Connected(Side::Discord), start);
    core.handle(Event::Connected(Side::Minecraft), start);
    if keepalive_at_start {
        core.handle(Event::KeepAlive, start);
    }
    for (step, (event, seconds, expected)) in steps.into_iter().enumerate() {
        let now = start + Duration::from_secs(seconds);
        assert_eq!(decisions(core.handle(event, now)), expected, "step {step}");
    }
}

#[test]
fn a_connection_without_keepalives_for_30_seconds_reconnects() {
    run(
        true,
        vec![
            (Event::Tick, 30, vec![]),
            (Event::Tick, 31, silence(31)),
            (Event::Tick, 32, vec![]),
        ],
    );
}

#[test]
fn keepalives_keep_the_connection() {
    run(
        true,
        vec![
            (Event::KeepAlive, 20, vec![]),
            (Event::Tick, 31, vec![]),
            (Event::KeepAlive, 45, vec![]),
            (Event::Tick, 75, vec![]),
            (Event::Tick, 76, silence(76)),
        ],
    );
}

#[test]
fn a_client_that_does_not_answer_the_reconnect_stops_the_bridge() {
    run(
        true,
        vec![
            (Event::Tick, 31, silence(31)),
            (Event::Tick, 151, vec![]),
            (
                Event::Tick,
                152,
                vec![Action::Stop(StopReason::MinecraftStuck)],
            ),
            (Event::Tick, 153, vec![]),
        ],
    );
}

#[test]
fn a_reconnect_that_comes_back_starts_the_watch_again() {
    run(
        true,
        vec![
            (Event::Tick, 31, silence(31)),
            (
                Event::Disconnected(Side::Minecraft),
                32,
                vec![disconnected_alert(None, 32)],
            ),
            (
                Event::Connected(Side::Minecraft),
                40,
                vec![bridge_alert(
                    AlertKind::Connected,
                    "Connected to Hypixel",
                    GREEN,
                    &[("Offline", "<t:1700000032:T> to <t:1700000040:T>")],
                    40,
                )],
            ),
            (Event::KeepAlive, 40, vec![]),
            (Event::Tick, 70, vec![]),
            (Event::Tick, 71, silence(71)),
            (
                Event::Disconnected(Side::Minecraft),
                72,
                vec![disconnected_alert(None, 72)],
            ),
            (Event::Tick, 300, vec![]),
        ],
    );
}

#[test]
fn the_watch_starts_with_the_first_keepalive_of_a_session() {
    run(
        false,
        vec![
            (Event::Tick, 600, vec![]),
            (Event::KeepAlive, 600, vec![]),
            (Event::Tick, 631, silence(631)),
        ],
    );
}

// A login in which Hypixel sends a keepalive before the account is in the game, and which then
// fails.
fn core_after_a_failed_login(start: Instant) -> Core {
    let mut core = core_from(settings());
    core.handle(Event::Connected(Side::Discord), start);
    core.handle(Event::KeepAlive, start);
    let failed = Event::ConnectFailed("Connection refused".into());
    assert_eq!(
        without_tries(decisions(core.handle(failed, start))),
        [bridge_alert(
            AlertKind::Problem,
            "Connection to Hypixel failed",
            RED,
            &[("Error", "Connection refused")],
            0
        )]
    );
    core
}

#[test]
fn a_keepalive_of_a_login_that_fails_starts_no_watch() {
    let start = Instant::now();
    let mut core = core_after_a_failed_login(start);
    for second in 1..=180 {
        let now = start + Duration::from_secs(second);
        assert_eq!(
            decisions(core.handle(Event::Tick, now)),
            [],
            "second {second}"
        );
    }
}

#[test]
fn the_watch_works_after_a_failed_login() {
    let start = Instant::now();
    let at = |second| start + Duration::from_secs(second);
    let mut core = core_after_a_failed_login(start);
    core.handle(Event::Connected(Side::Minecraft), at(10));
    core.handle(Event::KeepAlive, at(11));
    assert_eq!(decisions(core.handle(Event::Tick, at(41))), []);
    assert_eq!(decisions(core.handle(Event::Tick, at(42))), silence(42));
}
