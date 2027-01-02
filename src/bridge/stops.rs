use std::time::SystemTime;

use super::cards::{RED, unix};
use super::log_entry::LogEntry;
use super::{Action, AlertKind, Mark};

// A signal is the usual stop, and any other reason is a failure. A stalled or stopped core posts
// nothing, but the text is there for each reason.
pub(super) fn stopping(reason: StopReason) -> Action {
    let why = match reason {
        StopReason::Sigterm | StopReason::Sigint => "The host stopped Hybridge.",
        StopReason::Core => "The bridge's main task crashed.",
        StopReason::CoreStalled => "The bridge's main task was stuck for a minute.",
        StopReason::DiscordGateway => "Discord closed the connection for good.",
        StopReason::MinecraftThread => "The Hypixel client crashed.",
        StopReason::MinecraftStuck => "The Hypixel client didn't reconnect.",
        StopReason::TokenRefresh => "The refresh of the bridge account's login crashed.",
        StopReason::DiscordPosts => "Posting to Discord crashed.",
        StopReason::DiscordEdits => "Editing messages on Discord crashed.",
        StopReason::SlashCommands => "Setting the slash commands crashed.",
        StopReason::RoleSync => "Role sync crashed.",
        StopReason::DatabaseWriter => "Saving to the database crashed.",
        StopReason::HealthServer => "The health check server failed.",
        StopReason::MetricsServer => "The metrics server failed.",
    };
    let icon = match reason {
        StopReason::Sigterm | StopReason::Sigint => Mark::Offline,
        _ => Mark::Error,
    };
    let entry = LogEntry::new(icon, "Hybridge is stopping", RED).fact("Reason", why);
    Action::alert(AlertKind::Stopping, entry)
}

pub(super) fn unexpected_stop(alive: SystemTime) -> Action {
    let entry = LogEntry::new(Mark::Error, "Restarted unexpectedly", RED)
        .fact("Last running", format!("<t:{}:f>", unix(alive)));
    Action::alert(AlertKind::UnexpectedStop, entry)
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
