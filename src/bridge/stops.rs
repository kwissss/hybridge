use std::time::SystemTime;

use super::cards::{RED, alert, unix};
use super::{Action, AlertKind};

// A signal is the usual stop, so only a failure gets a reason. A stalled or stopped core posts
// nothing, but the text is there for each reason.
pub(super) fn stopping(reason: StopReason) -> Action {
    let why = match reason {
        StopReason::Sigterm | StopReason::Sigint => {
            return Action::alert(
                AlertKind::Stopping,
                alert("Hybridge is stopping.".into(), RED),
            );
        }
        StopReason::Core => "the bridge's main task crashed",
        StopReason::CoreStalled => "the bridge's main task was stuck for a minute",
        StopReason::DiscordGateway => "Discord closed the connection for good",
        StopReason::MinecraftThread => "the Hypixel client crashed",
        StopReason::MinecraftStuck => "the Hypixel client didn't reconnect",
        StopReason::TokenRefresh => "the refresh of the bridge account's login crashed",
        StopReason::DiscordPosts => "posting to Discord crashed",
        StopReason::DiscordEdits => "editing messages on Discord crashed",
        StopReason::SlashCommands => "setting the slash commands crashed",
        StopReason::RoleSync => "role sync crashed",
        StopReason::DatabaseWriter => "saving to the database crashed",
        StopReason::HealthServer => "the health check server failed",
        StopReason::MetricsServer => "the metrics server failed",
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

// Why the bridge stops: a signal, the part of the bridge that stopped, or a stuck core.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StopReason {
    Sigterm,
    Sigint,
    Core,
    // The core finished no event for longer than the liveness probe allows.
    CoreStalled,
    DiscordGateway,
    MinecraftThread,
    // Hypixel went silent, and the client neither closed the connection nor connected again.
    MinecraftStuck,
    TokenRefresh,
    DiscordPosts,
    DiscordEdits,
    SlashCommands,
    RoleSync,
    DatabaseWriter,
    HealthServer,
    MetricsServer,
}

impl StopReason {
    pub fn name(self) -> &'static str {
        match self {
            StopReason::Sigterm => "sigterm",
            StopReason::Sigint => "sigint",
            StopReason::Core => "core",
            StopReason::CoreStalled => "core_stalled",
            StopReason::DiscordGateway => "discord_gateway",
            StopReason::MinecraftThread => "minecraft_thread",
            StopReason::MinecraftStuck => "minecraft_stuck",
            StopReason::TokenRefresh => "token_refresh",
            StopReason::DiscordPosts => "discord_posts",
            StopReason::DiscordEdits => "discord_edits",
            StopReason::SlashCommands => "slash_commands",
            StopReason::RoleSync => "role_sync",
            StopReason::DatabaseWriter => "database_writer",
            StopReason::HealthServer => "health_server",
            StopReason::MetricsServer => "metrics_server",
        }
    }
}
