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
        StopReason::Core => "the bridge's main task stopped",
        StopReason::CoreStalled => "the bridge's main task was stuck for a minute",
        StopReason::DiscordGateway => "the connection to Discord stopped",
        StopReason::MinecraftThread => "the connection to Hypixel stopped",
        StopReason::TokenRefresh => "the refresh of the bridge account's login stopped",
        StopReason::DiscordPosts => "posting to Discord stopped",
        StopReason::DiscordEdits => "editing messages on Discord stopped",
        StopReason::RoleSync => "role sync stopped",
        StopReason::DatabaseWriter => "saving to the database stopped",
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
