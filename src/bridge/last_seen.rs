use std::collections::{HashMap, HashSet};
use std::time::{Instant, SystemTime};

use super::chat_line::Notification;
use super::lookups::UuidUse;
use super::panel_pages::Area;
use super::{Action, Core};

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
    // By lowercase name, as the member list and the guild notifications since then show.
    online: HashSet<String>,
    check: Option<Check>,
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
        }
    }

    pub fn online(&self, player: &str) -> bool {
        self.online.contains(&player.to_ascii_lowercase())
    }

    pub fn presence(&self, player: &str) -> Presence {
        if self.online(player) {
            return Presence::Online;
        }
        self.of_player(player)
            .map_or(Presence::NotSeen, Presence::Seen)
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.rows.values().map(|row| row.name.as_str())
    }

    // A row takes a member's new name at a sighting and after a full member list.
    pub fn of_player(&self, player: &str) -> Option<SystemTime> {
        self.rows
            .values()
            .find(|row| row.name.eq_ignore_ascii_case(player))
            .map(|row| row.at)
    }

    pub fn name_of(&self, uuid: &str) -> Option<&str> {
        self.rows.get(uuid).map(|row| row.name.as_str())
    }

    pub fn uuid_of(&self, player: &str) -> Option<&str> {
        self.rows
            .values()
            .find(|row| row.name.eq_ignore_ascii_case(player))
            .map(|row| row.uuid.as_str())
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
                return vec![];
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
        let before = self.last_seen.rows.get(&uuid).map(|row| row.name.clone());
        let row = Seen {
            uuid: uuid.clone(),
            name: player.clone(),
            at,
        };
        self.last_seen.rows.insert(uuid, row.clone());
        let mut actions = vec![Action::SaveSeen(row)];
        if let Some(old) = before.filter(|old| !old.eq_ignore_ascii_case(&player)) {
            actions.extend(self.name_changed(&old, &player));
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
            let outcomes = self.lookups.find_uuid(name, UuidUse::Listed, now);
            actions.extend(self.lookup_outcomes(outcomes, now));
        }
        actions.extend(self.settle_last_seen());
        actions
    }

    // On success, the player is Mojang's spelling of the name.
    pub(super) fn listed_found(
        &mut self,
        player: String,
        uuid: Result<String, String>,
    ) -> Vec<Action> {
        let Some(check) = self.last_seen.check.as_mut() else {
            return vec![];
        };
        if !check.waiting.remove(&player.to_ascii_lowercase()) {
            return vec![];
        }
        match uuid {
            Ok(uuid) => {
                check.found.insert(uuid, player);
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
        let mut changes = Vec::new();
        self.last_seen.rows.retain(|uuid, row| {
            if check.listed.contains(&row.name.to_ascii_lowercase()) {
                return true;
            }
            match check.found.get(uuid) {
                Some(name) => {
                    changes.push((std::mem::replace(&mut row.name, name.clone()), name.clone()));
                    actions.push(Action::SaveSeen(row.clone()));
                    true
                }
                None if check.failed => true,
                None => {
                    actions.push(Action::ForgetSeen(uuid.clone()));
                    false
                }
            }
        });
        for (old, new) in changes {
            actions.extend(self.name_changed(&old, &new));
        }
        actions
    }

    pub(super) fn left_found(&mut self, uuid: String) -> Vec<Action> {
        match self.last_seen.rows.remove(&uuid) {
            Some(_) => vec![Action::ForgetSeen(uuid)],
            None => vec![],
        }
    }
}
