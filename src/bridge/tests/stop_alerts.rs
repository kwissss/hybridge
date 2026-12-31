use super::*;

fn alerts(actions: Vec<Action>) -> Vec<Action> {
    actions
        .into_iter()
        .filter(|action| matches!(action, Action::Alert { .. }))
        .collect()
}

#[test]
fn the_stopping_alert_names_a_failed_part() {
    let failed = |why: &str| {
        let text = format!("Hybridge is stopping, because {why}.");
        alert(AlertKind::Stopping, &text, RED)
    };
    let signal = || alert(AlertKind::Stopping, "Hybridge is stopping.", RED);
    let reasons = [
        (StopReason::Sigterm, signal()),
        (StopReason::Sigint, signal()),
        (StopReason::Core, failed("the bridge's main task crashed")),
        (
            StopReason::CoreStalled,
            failed("the bridge's main task was stuck for a minute"),
        ),
        (
            StopReason::DiscordGateway,
            failed("Discord closed the connection for good"),
        ),
        (
            StopReason::MinecraftThread,
            failed("the Hypixel client crashed"),
        ),
        (
            StopReason::MinecraftStuck,
            failed("the Hypixel client didn't reconnect"),
        ),
        (
            StopReason::TokenRefresh,
            failed("the refresh of the bridge account's login crashed"),
        ),
        (
            StopReason::DiscordPosts,
            failed("posting to Discord crashed"),
        ),
        (
            StopReason::DiscordEdits,
            failed("editing messages on Discord crashed"),
        ),
        (
            StopReason::SlashCommands,
            failed("setting the slash commands crashed"),
        ),
        (StopReason::RoleSync, failed("role sync crashed")),
        (
            StopReason::DatabaseWriter,
            failed("saving to the database crashed"),
        ),
        (
            StopReason::HealthServer,
            failed("the health check server failed"),
        ),
        (
            StopReason::MetricsServer,
            failed("the metrics server failed"),
        ),
    ];
    for (reason, expected) in reasons {
        let (mut core, now) = ready_core();
        assert_eq!(
            alerts(core.handle(Event::ShuttingDown(reason), now)),
            [expected],
            "{reason:?}"
        );
    }
}

pub(super) fn saved_downtimes(actions: Vec<Action>) -> Vec<Downtime> {
    actions
        .into_iter()
        .find_map(|action| match action {
            Action::Save(Part::Downtimes(downtimes)) => Some(downtimes),
            _ => None,
        })
        .expect("a save of the downtimes")
}

fn restarted(downtimes: Vec<Downtime>) -> Vec<Action> {
    let mut core = core_from((
        settings().with_wall_start(wall(3_600)),
        Kept {
            downtimes,
            ..Kept::default()
        },
    ));
    alerts(core.handle(Event::Tick, Instant::now()))
}

// The running bridge saved that it was alive 302 seconds after the wall clock of the settings,
// and then it crashed, so it saved no stop.
#[test]
fn a_start_after_a_run_without_a_stop_alerts_with_the_time_last_alive() {
    let (mut core, now) = connected_core();
    let alive = saved_downtimes(core.handle(Event::Tick, now + Duration::from_secs(300)));
    assert_eq!(
        restarted(alive),
        [alert(
            AlertKind::UnexpectedStop,
            "Hybridge restarted after an unexpected stop. It was last alive at <t:1700000302:f>.",
            RED
        )]
    );
}

#[test]
fn a_start_after_a_stop_gives_no_unexpected_stop_alert() {
    let (mut core, now) = connected_core();
    core.handle(Event::Tick, now + Duration::from_secs(300));
    let stopped = core.handle(
        Event::ShuttingDown(StopReason::MinecraftThread),
        now + Duration::from_secs(400),
    );
    assert_eq!(restarted(saved_downtimes(stopped)), []);
}
