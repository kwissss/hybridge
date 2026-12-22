use std::time::{Duration, Instant};

use super::PlayerUuid;

// Hypixel's join line names no rank. The wait lets the rank of an invite arrive first, and one
// read covers the players who join together.
const RANK_WAIT: Duration = Duration::from_secs(10);

// Who joined, as the member list holds them.
#[derive(Clone, PartialEq)]
pub(super) enum Joined {
    Player(PlayerUuid),
    // The lowercase name of a player whom the player directory cannot turn into a UUID yet.
    Pending(String),
}

// The players who joined the guild and whose guild rank is not known yet, and the read of the
// member list for them. Only a join adds one, so a list without a rank starts no loop of reads.
#[derive(Default)]
pub(super) struct NewMembers {
    unranked: Vec<Joined>,
    // None once a read went out after the last join. One from before can miss the player.
    read_at: Option<Instant>,
}

impl NewMembers {
    pub(super) fn joined(&mut self, joined: Joined, now: Instant) {
        self.settled(&joined);
        let at = now + RANK_WAIT;
        // The time of a read for players who all got a rank or left counts no more.
        let earlier = self.read_at.filter(|_| !self.unranked.is_empty());
        self.read_at = Some(earlier.map_or(at, |earlier| earlier.min(at)));
        self.unranked.push(joined);
    }

    // The player got a rank or left.
    pub(super) fn settled(&mut self, joined: &Joined) {
        self.unranked.retain(|member| member != joined);
    }

    pub(super) fn named(&mut self, name: &str, uuid: PlayerUuid) {
        for member in &mut self.unranked {
            if matches!(member, Joined::Pending(pending) if pending == name) {
                *member = Joined::Player(uuid);
            }
        }
    }

    pub(super) fn read_due(&self, now: Instant) -> bool {
        !self.unranked.is_empty() && self.read_at.is_some_and(|at| now >= at)
    }

    pub(super) fn read_sent(&mut self) {
        self.read_at = None;
    }

    pub(super) fn read_failed(&mut self, retry: Instant) {
        self.read_at = Some(retry);
    }

    pub(super) fn listed(&mut self, ranked: impl Fn(&Joined) -> bool) {
        let missed = self.read_at.is_some();
        self.unranked.retain(|member| missed && !ranked(member));
    }
}
