use std::collections::HashMap;
use std::time::{Duration, Instant};

use super::PlayerUuid;

// Hypixel's join line names no rank. The wait lets the rank of an invite arrive first, and one
// read covers the players who join together.
const RANK_WAIT: Duration = Duration::from_secs(10);

// Who joined, as the member list holds them.
#[derive(PartialEq, Eq, Hash)]
pub(super) enum Joined {
    Player(PlayerUuid),
    // The lowercase name of a player whom the player directory cannot turn into a UUID yet.
    Pending(String),
}

impl Joined {
    fn new(key: &str, uuid: Option<PlayerUuid>) -> Self {
        uuid.map_or_else(|| Self::Pending(key.into()), Self::Player)
    }
}

#[derive(Default)]
pub(super) struct NewMembers {
    // The joins that the bridge saw since the last full list. A player who left stays in here.
    joined_at: HashMap<Joined, Instant>,
    // The players who joined the guild and whose guild rank is not known yet. Only a join adds
    // one, so a list without a rank starts no loop of reads. Each has the time of the read for
    // the player, which is None once a read went out after the join. One from before can miss the
    // player.
    unranked: HashMap<Joined, Option<Instant>>,
}

impl NewMembers {
    // The key is the name of the game's line in lowercase.
    pub(super) fn joined(&mut self, key: &str, uuid: Option<PlayerUuid>, at: Instant) {
        self.settled(key, uuid);
        self.joined_at.insert(Joined::new(key, uuid), at);
        (self.unranked).insert(Joined::new(key, uuid), Some(at + RANK_WAIT));
    }

    // The player got a rank or left. A join before the UUID was known holds them by the name.
    pub(super) fn settled(&mut self, key: &str, uuid: Option<PlayerUuid>) {
        self.unranked.remove(&Joined::new(key, None));
        self.unranked.remove(&Joined::new(key, uuid));
    }

    // Whether the name is of a player who joined.
    pub(super) fn named(&mut self, key: &str, uuid: PlayerUuid) -> bool {
        if let Some(read_at) = self.unranked.remove(&Joined::new(key, None)) {
            self.unranked.insert(Joined::Player(uuid), read_at);
        }
        let joined = self.joined_at.remove(&Joined::new(key, None));
        if let Some(at) = joined {
            self.joined_at.insert(Joined::Player(uuid), at);
        }
        joined.is_some()
    }

    pub(super) fn saw_join_since(&self, uuid: PlayerUuid, since: Instant) -> bool {
        (self.joined_at.get(&Joined::Player(uuid))).is_some_and(|at| *at >= since)
    }

    pub(super) fn read_due(&self, now: Instant) -> bool {
        (self.unranked.values().flatten()).any(|at| now >= *at)
    }

    pub(super) fn read_sent(&mut self) {
        self.unranked.values_mut().for_each(|at| *at = None);
    }

    // A player who joined after the failed read went out keeps the time of their own read.
    pub(super) fn read_failed(&mut self, retry: Instant) {
        for at in self.unranked.values_mut() {
            at.get_or_insert(retry);
        }
    }

    pub(super) fn listed(&mut self, ranked: impl Fn(&Joined) -> bool) {
        self.joined_at.clear();
        (self.unranked).retain(|member, at| at.is_some() && !ranked(member));
    }
}
