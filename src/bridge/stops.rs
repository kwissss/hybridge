use std::time::SystemTime;

use super::cards::{RED, YELLOW, alert, unix};
use super::{Action, AlertKind, StopReason};

// A signal is the usual stop, so only a failure gets a reason. A stalled or stopped core posts
// nothing, but the text is there for each reason.
pub(super) fn stopping(reason: StopReason) -> Action {
    let why = match reason {
        StopReason::Sigterm | StopReason::Sigint => {
            return Action::alert(
                AlertKind::Stopping,
                alert("Hybridge is stopping.".into(), YELLOW),
            );
        }
        StopReason::Core => "the core stopped",
        StopReason::CoreStalled => "the core was stuck for 5 minutes",
        StopReason::DiscordGateway => "the connection to Discord stopped",
        StopReason::MinecraftThread => "the Minecraft thread stopped",
        StopReason::TokenRefresh => "the Microsoft login refresh stopped",
        StopReason::DiscordPosts => "the queue of Discord posts stopped",
        StopReason::DiscordEdits => "the queue of Discord edits stopped",
        StopReason::RoleSync => "the queue of role changes stopped",
        StopReason::DatabaseWriter => "the database writer stopped",
        StopReason::HealthServer => "the health check server stopped",
        StopReason::MetricsServer => "the metrics server stopped",
    };
    let text = format!("Hybridge is stopping, because {why}.");
    Action::alert(AlertKind::Stopping, alert(text, RED))
}

pub(super) fn unexpected_stop(alive: SystemTime) -> Action {
    let text = format!(
        "Hybridge restarted after an unexpected stop. It was last alive at <t:{}:f>.",
        unix(alive)
    );
    Action::alert(AlertKind::UnexpectedStop, alert(text, RED))
}
