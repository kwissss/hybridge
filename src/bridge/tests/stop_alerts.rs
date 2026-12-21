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
    let signal = || alert(AlertKind::Stopping, "Hybridge is stopping.", YELLOW);
    let reasons = [
        (StopReason::Sigterm, signal()),
        (StopReason::Sigint, signal()),
        (StopReason::Core, failed("the core stopped")),
        (
            StopReason::CoreStalled,
            failed("the core was stuck for 5 minutes"),
        ),
        (
            StopReason::DiscordGateway,
            failed("the connection to Discord stopped"),
        ),
        (
            StopReason::MinecraftThread,
            failed("the Minecraft thread stopped"),
        ),
        (
            StopReason::TokenRefresh,
            failed("the Microsoft login refresh stopped"),
        ),
        (
            StopReason::DiscordPosts,
            failed("the queue of Discord posts stopped"),
        ),
        (
            StopReason::DiscordEdits,
            failed("the queue of Discord edits stopped"),
        ),
        (
            StopReason::RoleSync,
            failed("the queue of role changes stopped"),
        ),
        (
            StopReason::DatabaseWriter,
            failed("the database writer stopped"),
        ),
        (
            StopReason::HealthServer,
            failed("the health check server stopped"),
        ),
        (
            StopReason::MetricsServer,
            failed("the metrics server stopped"),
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
