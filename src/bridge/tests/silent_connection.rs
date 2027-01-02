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

fn silence() -> Vec<Action> {
    vec![
        alert(
            AlertKind::MinecraftSilent,
            "Hypixel stopped answering, so the bridge is reconnecting.",
            YELLOW,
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
            (Event::Tick, 31, silence()),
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
            (Event::Tick, 76, silence()),
        ],
    );
}

#[test]
fn a_client_that_does_not_answer_the_reconnect_stops_the_bridge() {
    run(
        true,
        vec![
            (Event::Tick, 31, silence()),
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
    let disconnected = || alert(AlertKind::Disconnected, "Disconnected from Hypixel.", RED);
    run(
        true,
        vec![
            (Event::Tick, 31, silence()),
            (
                Event::Disconnected(Side::Minecraft),
                32,
                vec![disconnected()],
            ),
            (
                Event::Connected(Side::Minecraft),
                40,
                vec![alert(AlertKind::Connected, "Connected to Hypixel.", GREEN)],
            ),
            (Event::KeepAlive, 40, vec![]),
            (Event::Tick, 70, vec![]),
            (Event::Tick, 71, silence()),
            (
                Event::Disconnected(Side::Minecraft),
                72,
                vec![disconnected()],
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
            (Event::Tick, 631, silence()),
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
        decisions(core.handle(failed, start)),
        [alert(
            AlertKind::Problem,
            "Cannot connect to Hypixel: Connection refused",
            RED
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
    assert_eq!(decisions(core.handle(Event::Tick, at(42))), silence());
}
