use std::num::NonZeroU64;
use std::time::Instant;

use super::setting::KEYS;
use super::{Action, Core, Part};
use crate::config::Source;

impl Core {
    pub(super) fn removed_from_server(&mut self, server: NonZeroU64, now: Instant) -> Vec<Action> {
        self.discord_access.servers.remove(&server);
        if self.discord_access.pinned != Some(server) {
            return vec![];
        }
        self.discord_access.pinned = None;
        let mut actions = vec![Action::Save(Part::BridgeServer(None))];
        actions.extend(self.forget_server(false, now));
        actions
    }

    // The channels and roles of the old server mean nothing on the next one, so the next
    // /config starts them over. A variable's setting stays, and only its stored value goes.
    fn forget_server(&mut self, on_server: bool, now: Instant) -> Vec<Action> {
        let keys: Vec<_> = KEYS.into_iter().filter(|key| key.server_bound()).collect();
        for &key in &keys {
            if self.settings.locked(key).is_none() {
                self.settings.set(key, key.default_value());
                self.settings.set_source(key, Source::Default);
            }
        }
        let mut actions = vec![Action::ForgetSettings(
            keys.iter().map(|key| key.name()).collect(),
        )];
        actions.extend(self.permissions.forget().map(Action::Save));
        actions.extend(self.forget_server_roles());
        actions.extend(self.forget_sign_up(on_server, now));
        actions.extend(self.close_all_panels());
        actions
    }
}
