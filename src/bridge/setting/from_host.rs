use std::num::NonZeroU64;
use std::time::SystemTime;

use super::{Key, SettingValue, Settings};
use crate::bridge::{ByKey, HypixelKey};
use crate::config::Source;

// What only the host sets, and the variables that lock a setting of the panel.
impl Settings {
    pub fn new(
        hypixel_keys: ByKey<bool>,
        wall_start: SystemTime,
        server: Option<NonZeroU64>,
        backups: u32,
        raw_commands: bool,
        test_webhook: Option<NonZeroU64>,
        values: &[(Key, SettingValue, Source)],
    ) -> Self {
        let mut settings = Settings {
            hypixel_keys,
            wall_start,
            server,
            backups,
            raw_commands,
            test_webhook,
            ..Settings::default()
        };
        for (key, value, source) in values {
            settings.set(*key, value.clone());
            settings.sources.push((*key, source.clone()));
        }
        settings
    }

    pub(in crate::bridge) fn has_key(&self, key: HypixelKey) -> bool {
        *self.hypixel_keys.of(key)
    }

    pub fn wall_start(&self) -> SystemTime {
        self.wall_start
    }

    pub fn server(&self) -> Option<NonZeroU64> {
        self.server
    }

    pub fn with_admin_users(mut self, admin_users: Vec<NonZeroU64>) -> Self {
        self.admin_users = admin_users;
        self
    }

    pub(in crate::bridge) fn admin_users(&self) -> &[NonZeroU64] {
        &self.admin_users
    }

    pub fn with_update_check(mut self, update_check: bool) -> Self {
        self.update_check = update_check;
        self
    }

    pub(in crate::bridge) fn update_check(&self) -> bool {
        self.update_check
    }

    pub(in crate::bridge) fn backups(&self) -> u32 {
        self.backups
    }

    pub(in crate::bridge) fn raw_commands(&self) -> bool {
        self.raw_commands
    }

    pub(in crate::bridge) fn test_webhook(&self) -> Option<NonZeroU64> {
        self.test_webhook
    }

    pub(in crate::bridge) fn version(&self) -> &'static str {
        self.version
    }

    pub fn set_source(&mut self, key: Key, source: Source) {
        self.sources.retain(|(other, _)| *other != key);
        self.sources.push((key, source));
    }

    // The variable that sets this setting, which the panel then cannot change.
    pub fn locked(&self, key: Key) -> Option<&str> {
        let source = self.sources.iter().find(|(other, _)| *other == key);
        match source.map(|(_, source)| source) {
            Some(Source::Env { var } | Source::SecretFile { var, .. }) => Some(var),
            Some(Source::Default | Source::Discord) | None => None,
        }
    }
}
