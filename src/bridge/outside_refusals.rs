use std::collections::HashMap;
use std::time::{Duration, Instant};

use super::PlayerUuid;

const REFUSAL_COUNTS: Duration = Duration::from_secs(300);

// The players whom Hypixel refused to read with the Guild key, because they are outside its guild.
#[derive(Default)]
pub(super) struct OutsideRefusals(HashMap<PlayerUuid, Instant>);

impl OutsideRefusals {
    pub fn insert(&mut self, uuid: PlayerUuid, now: Instant) {
        (self.0).retain(|_, at| now.duration_since(*at) < REFUSAL_COUNTS);
        self.0.insert(uuid, now);
    }

    pub fn counts(&self, uuid: PlayerUuid, now: Instant) -> bool {
        (self.0.get(&uuid)).is_some_and(|at| now.duration_since(*at) < REFUSAL_COUNTS)
    }

    pub fn forget(&mut self, uuid: PlayerUuid) {
        self.0.remove(&uuid);
    }
}
