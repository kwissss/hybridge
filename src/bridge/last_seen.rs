use std::collections::{HashMap, HashSet};
use std::time::{Instant, SystemTime};

use super::chat_line::Notification;
use super::lookups::UuidUse;
use super::{Action, Core};

// When a guild member was last in the game. The UUID keeps it across name changes.
#[derive(Debug, Clone, PartialEq)]
pub struct Seen {
    pub uuid: String,
    // The name that the member had then.
    pub name: String,
    pub at: SystemTime,
}

#[derive(Default)]
pub(super) struct LastSeen {
    // By UUID.
    rows: HashMap<String, Seen>,
    // By lowercase name, as the member list and the guild notifications since then show.
    online: HashSet<String>,
}

impl LastSeen {
    pub fn new(rows: Vec<Seen>) -> Self {
        Self {
            rows: rows
                .into_iter()
                .map(|row| (row.uuid.clone(), row))
                .collect(),
            online: HashSet::new(),
        }
    }

    pub fn online(&self, player: &str) -> bool {
        self.online.contains(&player.to_ascii_lowercase())
    }

    // A member who changed their name shows under the old name until they are seen again.
    pub fn of_player(&self, player: &str) -> Option<SystemTime> {
        self.rows
            .values()
            .find(|row| row.name.eq_ignore_ascii_case(player))
            .map(|row| row.at)
    }
}

impl Core {
    // The bridge account is in the game whenever the bridge runs, and its echoes come often.
    pub(super) fn seen(&mut self, player: &str, now: Instant) -> Vec<Action> {
        if self.bridge_account.is(player) {
            return vec![];
        }
        let at = self.wall_time(now);
        let outcomes = self
            .lookups
            .find_uuid(player.to_string(), UuidUse::Seen(at), now);
        self.lookup_outcomes(outcomes, now)
    }

    pub(super) fn seen_in_chat(&mut self, player: &str, now: Instant) -> Vec<Action> {
        self.last_seen.online.insert(player.to_ascii_lowercase());
        self.seen(player, now)
    }

    pub(super) fn seen_notification(
        &mut self,
        kind: Notification,
        player: &str,
        now: Instant,
    ) -> Vec<Action> {
        let key = player.to_ascii_lowercase();
        match kind {
            Notification::LoggedIn => {
                self.last_seen.online.insert(key);
            }
            Notification::LoggedOut => {
                self.last_seen.online.remove(&key);
            }
            Notification::LeftGuild | Notification::Kicked => {
                self.last_seen.online.remove(&key);
                let outcomes = self
                    .lookups
                    .find_uuid(player.to_string(), UuidUse::Left, now);
                return self.lookup_outcomes(outcomes, now);
            }
            _ => return vec![],
        }
        self.seen(player, now)
    }

    // The members with an online dot in a full member list.
    pub(super) fn seen_in_list(&mut self, online: Vec<String>, now: Instant) -> Vec<Action> {
        self.last_seen.online = online
            .iter()
            .map(|name| name.to_ascii_lowercase())
            .collect();
        online
            .iter()
            .flat_map(|player| self.seen(player, now))
            .collect()
    }

    // A slow answer never moves a member's time back.
    pub(super) fn seen_found(
        &mut self,
        player: String,
        uuid: String,
        at: SystemTime,
    ) -> Vec<Action> {
        if self
            .last_seen
            .rows
            .get(&uuid)
            .is_some_and(|row| row.at > at)
        {
            return vec![];
        }
        let row = Seen {
            uuid: uuid.clone(),
            name: player,
            at,
        };
        self.last_seen.rows.insert(uuid, row.clone());
        vec![Action::SaveSeen(row)]
    }

    pub(super) fn left_found(&mut self, uuid: String) -> Vec<Action> {
        match self.last_seen.rows.remove(&uuid) {
            Some(_) => vec![Action::ForgetSeen(uuid)],
            None => vec![],
        }
    }
}
