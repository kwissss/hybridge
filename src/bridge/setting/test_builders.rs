use std::num::NonZeroU64;
use std::time::SystemTime;

use super::{Key, Settings};
use crate::config::Source;

impl Settings {
    pub(in crate::bridge) fn with_sources(mut self, sources: Vec<(Key, Source)>) -> Self {
        self.sources = sources;
        self
    }

    pub(in crate::bridge) fn with_lookups(mut self, lookups: bool) -> Self {
        self.hypixel_keys.application = lookups;
        self
    }

    pub(in crate::bridge) fn with_guild_key(mut self, guild_key: bool) -> Self {
        self.hypixel_keys.guild = guild_key;
        self
    }

    pub(in crate::bridge) fn with_server(mut self, server: Option<NonZeroU64>) -> Self {
        self.server = server;
        self
    }

    pub(in crate::bridge) fn with_wall_start(mut self, wall_start: SystemTime) -> Self {
        self.wall_start = wall_start;
        self
    }

    pub(in crate::bridge) fn with_backups(mut self, backups: u32) -> Self {
        self.backups = backups;
        self
    }

    pub(in crate::bridge) fn with_raw_commands(mut self, raw_commands: bool) -> Self {
        self.raw_commands = raw_commands;
        self
    }

    pub(in crate::bridge) fn with_test_webhook(mut self, webhook: NonZeroU64) -> Self {
        self.test_webhook = Some(webhook);
        self
    }

    pub(in crate::bridge) fn with_version(mut self, version: &'static str) -> Self {
        self.version = version;
        self
    }
}
