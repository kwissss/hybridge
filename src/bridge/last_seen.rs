use std::collections::{HashMap, HashSet};
use std::time::{Instant, SystemTime};

use super::chat_line::Notification;
use super::directory::{Player, Waiting};
use super::{Action, Core, Part};

// When a guild member was last in the game. The UUID keeps it across name changes.
#[derive(Debug, Clone, PartialEq)]
pub struct Seen {
    pub uuid: String,
    pub at: SystemTime,
}

// A guild member in the game now, or the last time that the bridge saw them.
pub(super) enum Presence {
    Online,
    Seen(SystemTime),
    NotSeen,
}

#[derive(Default)]
pub(super) struct LastSeen {
    // By UUID.
    rows: HashMap<String, Seen>,
    // By UUID, as the member list and the guild notifications since then show.
    online: HashSet<String>,
    // A full member list lacks a row's UUID, and the check waits for the pending names, any of
    // which may be the row's member under a new name.
    check: bool,
    // The player was in the game at this time, and is in it now or not.
    pub(super) finding: Waiting<(SystemTime, bool)>,
}

impl LastSeen {
    pub fn new(rows: Vec<Seen>) -> Self {
        Self {
            rows: rows
                .into_iter()
                .map(|row| (row.uuid.clone(), row))
                .collect(),
            online: HashSet::new(),
            check: false,
            finding: Waiting::default(),
        }
    }

    pub fn uuids(&self) -> impl Iterator<Item = &str> {
        self.rows.keys().map(String::as_str)
    }

    pub fn has(&self, uuid: &str) -> bool {
        self.rows.contains_key(uuid)
    }

    fn saved(&self) -> Action {
        let mut rows: Vec<Seen> = self.rows.values().cloned().collect();
        rows.sort_by(|a, b| a.uuid.cmp(&b.uuid));
        Action::Save(Part::LastSeen(rows))
    }
}

impl Core {
    // The bridge account is in the game whenever the bridge runs.
    pub(super) fn presence(&self, uuid: &str) -> Presence {
        if self.bridge_account.is(uuid) && self.connections.minecraft() {
            return Presence::Online;
        }
        if self.last_seen.online.contains(uuid) {
            return Presence::Online;
        }
        self.last_seen
            .rows
            .get(uuid)
            .map_or(Presence::NotSeen, |row| Presence::Seen(row.at))
    }

    // The bridge account's echoes come often, and it has no row.
    pub(super) fn seen(&mut self, player: &str, online: bool, now: Instant) -> Vec<Action> {
        if self.bridge_account_named(player) {
            return vec![];
        }
        let at = self.wall_time(now);
        self.last_seen.finding.push(player, (at, online));
        self.find_uuid(player, now)
    }

    pub(super) fn seen_in_chat(&mut self, player: &str, now: Instant) -> Vec<Action> {
        self.seen(player, true, now)
    }

    // At the time of the line. A player whom the player directory found no UUID for gets no
    // time.
    pub(super) fn seen_notification(
        &mut self,
        kind: Notification,
        player: Option<&Player>,
        at: SystemTime,
    ) -> Vec<Action> {
        let online = match kind {
            Notification::LoggedIn => true,
            Notification::LoggedOut => false,
            _ => return vec![],
        };
        match player {
            Some(player) if !self.bridge_account.is(&player.uuid) => {
                self.seen_found(player.uuid.clone(), at, online)
            }
            _ => vec![],
        }
    }

    // The members with an online dot in a full member list.
    pub(super) fn seen_in_list(&mut self, online: Vec<String>, now: Instant) -> Vec<Action> {
        self.last_seen.online.clear();
        online
            .iter()
            .flat_map(|player| self.seen(player, true, now))
            .collect()
    }

    // A slow answer never moves a member's time back.
    pub(super) fn seen_found(&mut self, uuid: String, at: SystemTime, online: bool) -> Vec<Action> {
        if online {
            self.last_seen.online.insert(uuid.clone());
        } else {
            self.last_seen.online.remove(&uuid);
        }
        if self
            .last_seen
            .rows
            .get(&uuid)
            .is_some_and(|row| row.at > at)
        {
            return vec![];
        }
        self.last_seen.rows.insert(uuid.clone(), Seen { uuid, at });
        vec![self.last_seen.saved()]
    }

    // A member who left or changed their name while the bridge was offline keeps a row whose
    // UUID the list lacks.
    pub(super) fn last_seen_listed(&mut self) -> Vec<Action> {
        self.last_seen.check = true;
        self.settle_last_seen()
    }

    // A pending name without a UUID may be any row's member, so every row stays.
    pub(super) fn settle_last_seen(&mut self) -> Vec<Action> {
        if !self.last_seen.check || self.member_list_finding() {
            return vec![];
        }
        self.last_seen.check = false;
        let list = &self.member_list;
        if list.has_pending() {
            return vec![];
        }
        let before = self.last_seen.rows.len();
        self.last_seen.rows.retain(|uuid, _| list.has(uuid));
        if self.last_seen.rows.len() == before {
            return vec![];
        }
        vec![self.last_seen.saved()]
    }

    pub(super) fn left_found(&mut self, uuid: String) -> Vec<Action> {
        self.last_seen.online.remove(&uuid);
        match self.last_seen.rows.remove(&uuid) {
            Some(_) => vec![self.last_seen.saved()],
            None => vec![],
        }
    }
}
