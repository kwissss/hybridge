use std::collections::HashMap;
use std::time::{Duration, Instant};

use super::PlayerUuid;

const REFUSAL_COUNTS: Duration = Duration::from_secs(300);

// Hypixel can still refuse a new member for a moment after the join. The time is short, because each
// command about the player sends a request in it.
const NEW_MEMBER: Duration = Duration::from_secs(60);

// The players whom Hypixel refused to read with the Guild key, because they are outside its guild.
#[derive(Default)]
pub(super) struct OutsideRefusals {
    refused_at: HashMap<PlayerUuid, Instant>,
    joined_at: HashMap<PlayerUuid, Instant>,
}

impl OutsideRefusals {
    pub fn insert(&mut self, uuid: PlayerUuid, now: Instant) {
        self.forget_old_joins(now);
        if self.joined_at.contains_key(&uuid) {
            return;
        }
        (self.refused_at).retain(|_, at| now.duration_since(*at) < REFUSAL_COUNTS);
        self.refused_at.insert(uuid, now);
    }

    pub fn counts(&self, uuid: PlayerUuid, now: Instant) -> bool {
        (self.refused_at.get(&uuid)).is_some_and(|at| now.duration_since(*at) < REFUSAL_COUNTS)
    }

    pub fn joined(&mut self, uuid: PlayerUuid, at: Instant) {
        self.refused_at.remove(&uuid);
        self.forget_old_joins(at);
        self.joined_at.insert(uuid, at);
    }

    fn forget_old_joins(&mut self, now: Instant) {
        (self.joined_at).retain(|_, at| now.duration_since(*at) < NEW_MEMBER);
    }
}
