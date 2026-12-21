use super::*;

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

fn connected(start: Instant) -> Core {
    let mut core = core_from(settings());
    core.handle(Event::Connected(Side::Discord), start);
    core.handle(Event::Connected(Side::Minecraft), start);
    core.handle(Event::KeepAlive, start);
    core
}

#[test]
fn a_connection_without_keepalives_for_30_seconds_reconnects() {
    let start = Instant::now();
    let at = |seconds: u64| start + Duration::from_secs(seconds);
    let mut core = connected(start);
    let steps = [
        (Event::Tick, 30, vec![]),
        (
            Event::Tick,
            31,
            vec![
                alert(
                    AlertKind::GameSilent,
                    "Hypixel stopped answering, so the bridge is reconnecting.",
                    YELLOW,
                ),
                Action::ReconnectMinecraft,
            ],
        ),
        (Event::Tick, 32, vec![]),
    ];
    for (step, (event, seconds, expected)) in steps.into_iter().enumerate() {
        assert_eq!(
            decisions(core.handle(event, at(seconds))),
            expected,
            "step {step}"
        );
    }
}

#[test]
fn keepalives_keep_the_connection() {
    let start = Instant::now();
    let at = |seconds: u64| start + Duration::from_secs(seconds);
    let mut core = connected(start);
    let steps = [
        (Event::KeepAlive, 20),
        (Event::Tick, 31),
        (Event::KeepAlive, 45),
        (Event::Tick, 75),
    ];
    for (step, (event, seconds)) in steps.into_iter().enumerate() {
        assert_eq!(
            decisions(core.handle(event, at(seconds))),
            [],
            "step {step}"
        );
    }
    assert_eq!(
        decisions(core.handle(Event::Tick, at(76))),
        [
            alert(
                AlertKind::GameSilent,
                "Hypixel stopped answering, so the bridge is reconnecting.",
                YELLOW,
            ),
            Action::ReconnectMinecraft,
        ]
    );
}

#[test]
fn a_client_that_does_not_answer_the_reconnect_stops_the_bridge() {
    let start = Instant::now();
    let at = |seconds: u64| start + Duration::from_secs(seconds);
    let mut core = connected(start);
    core.handle(Event::Tick, at(31));
    let steps = [
        (151, vec![]),
        (152, vec![Action::Stop(StopReason::MinecraftStuck)]),
        (153, vec![]),
    ];
    for (step, (seconds, expected)) in steps.into_iter().enumerate() {
        assert_eq!(
            decisions(core.handle(Event::Tick, at(seconds))),
            expected,
            "step {step}"
        );
    }
}

#[test]
fn a_reconnect_that_comes_back_starts_the_watch_again() {
    let start = Instant::now();
    let at = |seconds: u64| start + Duration::from_secs(seconds);
    let mut core = connected(start);
    core.handle(Event::Tick, at(31));
    let steps = [
        (
            Event::Disconnected(Side::Minecraft),
            32,
            vec![alert(
                AlertKind::Disconnected,
                "Disconnected from Hypixel.",
                RED,
            )],
        ),
        (
            Event::Connected(Side::Minecraft),
            40,
            vec![alert(AlertKind::Connected, "Connected to Hypixel.", GREEN)],
        ),
        (Event::KeepAlive, 40, vec![]),
        (Event::Tick, 70, vec![]),
        (
            Event::Tick,
            71,
            vec![
                alert(
                    AlertKind::GameSilent,
                    "Hypixel stopped answering, so the bridge is reconnecting.",
                    YELLOW,
                ),
                Action::ReconnectMinecraft,
            ],
        ),
        (
            Event::Disconnected(Side::Minecraft),
            72,
            vec![alert(
                AlertKind::Disconnected,
                "Disconnected from Hypixel.",
                RED,
            )],
        ),
        (Event::Tick, 300, vec![]),
    ];
    for (step, (event, seconds, expected)) in steps.into_iter().enumerate() {
        assert_eq!(
            decisions(core.handle(event, at(seconds))),
            expected,
            "step {step}"
        );
    }
}

#[test]
fn the_watch_starts_with_the_first_keepalive_of_a_session() {
    let start = Instant::now();
    let mut core = core_from(settings());
    core.handle(Event::Connected(Side::Discord), start);
    core.handle(Event::Connected(Side::Minecraft), start);
    assert_eq!(
        decisions(core.handle(Event::Tick, start + Duration::from_secs(600))),
        []
    );
}
