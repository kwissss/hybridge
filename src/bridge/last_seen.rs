use std::collections::{HashMap, HashSet};
use std::time::{Instant, SystemTime};

use super::chat_line::Notification;
use super::directory::{Player, Unknown, Waiting};
use super::panel_pages::Area;
use super::{Action, Core, Part};

// When a guild member was last in the game. The UUID keeps it across name changes.
#[derive(Debug, Clone, PartialEq)]
pub struct Seen {
    pub uuid: String,
    // The member's newest name that the bridge knows.
    pub name: String,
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
    check: Option<Check>,
    // The player was in the game at this time, and is in it now or not.
    pub(super) finding: Waiting<(SystemTime, bool)>,
}

// A full member list without the name of a row, while Mojang names the UUIDs of the listed
// members who have no row. The row's member left, or is one of them under a new name.
struct Check {
    // Lowercase.
    listed: HashSet<String>,
    // Lowercase.
    waiting: HashSet<String>,
    // The name by UUID.
    found: HashMap<String, String>,
    failed: bool,
}

impl LastSeen {
    pub fn new(rows: Vec<Seen>) -> Self {
        Self {
            rows: rows
                .into_iter()
                .map(|row| (row.uuid.clone(), row))
                .collect(),
            online: HashSet::new(),
            check: None,
            finding: Waiting::default(),
        }
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.rows.values().map(|row| row.name.as_str())
    }

    pub fn name_of(&self, uuid: &str) -> Option<&str> {
        self.rows.get(uuid).map(|row| row.name.as_str())
    }

    pub fn row_of(&self, player: &str) -> Option<&Seen> {
        self.rows
            .values()
            .find(|row| row.name.eq_ignore_ascii_case(player))
    }

    fn saved(&self) -> Action {
        let mut rows: Vec<Seen> = self.rows.values().cloned().collect();
        rows.sort_by(|a, b| a.uuid.cmp(&b.uuid));
        Action::Save(Part::LastSeen(rows))
    }
}

impl Core {
    // The bridge account is in the game whenever the bridge runs.
    pub(super) fn presence(&self, player: &str) -> Presence {
        if self.bridge_account.is(player) && self.connections.minecraft() {
            return Presence::Online;
        }
        let Some(uuid) = self.uuid_of(player) else {
            return Presence::NotSeen;
        };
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
        if self.bridge_account.is(player) {
            return vec![];
        }
        let at = self.wall_time(now);
        self.last_seen.finding.push(player, (at, online));
        self.find_uuid(player, now)
    }

    pub(super) fn seen_in_chat(&mut self, player: &str, now: Instant) -> Vec<Action> {
        self.seen(player, true, now)
    }

    pub(super) fn seen_notification(
        &mut self,
        kind: Notification,
        player: &str,
        now: Instant,
    ) -> Vec<Action> {
        match kind {
            Notification::LoggedIn => self.seen(player, true, now),
            Notification::LoggedOut => self.seen(player, false, now),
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
    pub(super) fn seen_found(
        &mut self,
        player: Player,
        at: SystemTime,
        online: bool,
    ) -> Vec<Action> {
        let Player { uuid, name: player } = player;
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
        let before = self.last_seen.rows.get(&uuid).map(|row| row.name.clone());
        let row = Seen {
            uuid: uuid.clone(),
            name: player.clone(),
            at,
        };
        self.last_seen.rows.insert(uuid.clone(), row);
        let mut actions = vec![self.last_seen.saved()];
        if let Some(old) = before.filter(|old| !old.eq_ignore_ascii_case(&player)) {
            actions.extend(self.name_changed(&uuid, &old, &player));
        }
        actions
    }

    // A member who left or changed their name while the bridge was offline keeps a row under
    // a name that the list lacks. Only the UUID tells the two apart.
    pub(super) fn last_seen_listed(&mut self, members: &[String], now: Instant) -> Vec<Action> {
        let listed: HashSet<String> = members
            .iter()
            .map(|name| name.to_ascii_lowercase())
            .collect();
        let named: HashSet<String> = self
            .last_seen
            .rows
            .values()
            .map(|row| row.name.to_ascii_lowercase())
            .collect();
        if named.is_subset(&listed) {
            self.last_seen.check = None;
            return vec![];
        }
        let unknown: Vec<String> = members
            .iter()
            .filter(|name| {
                !named.contains(&name.to_ascii_lowercase()) && !self.bridge_account.is(name)
            })
            .cloned()
            .collect();
        self.last_seen.check = Some(Check {
            listed,
            waiting: unknown
                .iter()
                .map(|name| name.to_ascii_lowercase())
                .collect(),
            found: HashMap::new(),
            failed: false,
        });
        let mut actions = Vec::new();
        for name in unknown {
            actions.extend(self.find_uuid(&name, now));
        }
        actions.extend(self.settle_last_seen());
        actions
    }

    // On success, the player is the name as the player directory knows it.
    pub(super) fn listed_found(&mut self, found: Result<Player, Unknown>) -> Vec<Action> {
        let Some(check) = self.last_seen.check.as_mut() else {
            return vec![];
        };
        let name = match &found {
            Ok(player) => &player.name,
            Err(unknown) => &unknown.name,
        };
        if !check.waiting.remove(&name.to_ascii_lowercase()) {
            return vec![];
        }
        match found {
            Ok(Player { uuid, name }) => {
                check.found.insert(uuid, name);
            }
            Err(_) => check.failed = true,
        }
        let mut actions = self.settle_last_seen();
        if !actions.is_empty() {
            actions.extend(self.redraw_panels(|area| area == Area::Members));
        }
        actions
    }

    // A failed lookup leaves every row, because its member may be any of the unnamed ones.
    fn settle_last_seen(&mut self) -> Vec<Action> {
        let Some(check) = self
            .last_seen
            .check
            .take_if(|check| check.waiting.is_empty())
        else {
            return vec![];
        };
        let mut actions = Vec::new();
        let (mut changes, mut forgotten) = (Vec::new(), false);
        self.last_seen.rows.retain(|uuid, row| {
            if check.listed.contains(&row.name.to_ascii_lowercase()) {
                return true;
            }
            match check.found.get(uuid) {
                Some(name) => {
                    let old = std::mem::replace(&mut row.name, name.clone());
                    changes.push((uuid.clone(), old, name.clone()));
                    true
                }
                None if check.failed => true,
                None => {
                    forgotten = true;
                    false
                }
            }
        });
        if forgotten || !changes.is_empty() {
            actions.push(self.last_seen.saved());
        }
        for (uuid, old, new) in changes {
            actions.extend(self.name_changed(&uuid, &old, &new));
        }
        actions
    }

    pub(super) fn left_found(&mut self, uuid: String) -> Vec<Action> {
        self.last_seen.online.remove(&uuid);
        match self.last_seen.rows.remove(&uuid) {
            Some(_) => vec![self.last_seen.saved()],
            None => vec![],
        }
    }
}
