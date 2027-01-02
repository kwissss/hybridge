use std::collections::{BTreeSet, HashMap};
use std::time::{Duration, Instant, SystemTime};

use super::chat_line::Notification;
use super::directory::{Announcement, Player, Waiting};
use super::first_listed::{FirstListed, FirstListedTimes};
use super::stops;
use super::{Action, Core, Part, PlayerUuid, RowChanges};

// When a guild member was last in the game. The UUID keeps it across name changes.
#[derive(Debug, Clone, PartialEq)]
pub struct Seen {
    pub uuid: PlayerUuid,
    pub at: SystemTime,
}

// A crash or a kill gives the bridge no stop, so it can lose at most this much of a downtime.
const ALIVE: Duration = Duration::from_secs(5 * 60);

// A shorter gap changes no member's days away, and each reconnect makes one.
const SHORTEST_GAP: Duration = Duration::from_secs(5 * 60);

// A time when the bridge saw nobody, because it was not running or could not see the guild. The
// open one began with a stop, or when the bridge was last alive before a crash, and ends at the
// next start. No two of them overlap, because `away_since` subtracts each one.
#[derive(Debug, Clone, PartialEq)]
pub struct Downtime {
    pub since: SystemTime,
    pub until: Option<SystemTime>,
    // False only when it began with a crash or a kill.
    pub clean_stop: bool,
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
    rows: HashMap<PlayerUuid, Seen>,
    // Of the members without a row.
    pub(super) first_listed: FirstListedTimes,
    // Since the last save.
    written: BTreeSet<PlayerUuid>,
    removed: BTreeSet<PlayerUuid>,
    // By UUID, as the member list, the guild notifications, and the chat lines since then show, each
    // with the time when the bridge last saw it.
    online: HashMap<PlayerUuid, SystemTime>,
    // When the bridge last connected to Hypixel.
    connected: Option<SystemTime>,
    // A full member list lacks a row's UUID, and the check waits for the pending names, any of
    // which may be the row's member under a new name.
    check: bool,
    // The online members of the member list, with the time of the list.
    finding: Waiting<SystemTime>,
    // The closed ones. The open one is only in the store.
    downtimes: Vec<Downtime>,
    // Since when the bridge can't see the guild, because it is not connected to Hypixel or its
    // account is outside the guild. Only a full member list shows that it can again.
    gap: Option<SystemTime>,
    // When the store last got the time that the bridge was alive.
    alive_saved: Option<Instant>,
}

impl LastSeen {
    pub fn new(rows: Vec<Seen>, first_listed: Vec<FirstListed>, downtimes: Vec<Downtime>) -> Self {
        Self {
            rows: rows.into_iter().map(|row| (row.uuid, row)).collect(),
            first_listed: FirstListedTimes::new(first_listed),
            downtimes,
            ..Self::default()
        }
    }

    // The gap that is open, if it ended at this time.
    fn gap_until(&self, until: SystemTime) -> Option<Downtime> {
        let since = self.gap?;
        let length = until.duration_since(since).ok()?;
        (length >= SHORTEST_GAP).then_some(Downtime {
            since,
            until: Some(until),
            clean_stop: true,
        })
    }

    // A downtime that ended before every last seen time and every first listed time can change no
    // member's time away.
    fn forget_old_downtimes(&mut self) {
        let seen = self.rows.values().map(|row| row.at);
        let oldest = seen.chain(self.first_listed.oldest()).min();
        self.downtimes
            .retain(|downtime| oldest.is_some_and(|oldest| downtime.until >= Some(oldest)));
    }

    // The closed downtimes, the gap until the time that the bridge was alive, and an open downtime
    // since then.
    fn alive(&mut self, since: SystemTime, clean_stop: bool, now: Instant) -> Action {
        self.alive_saved = Some(now);
        let mut downtimes = self.downtimes.clone();
        downtimes.extend(self.gap_until(since));
        downtimes.push(Downtime {
            since,
            until: None,
            clean_stop,
        });
        Action::Save(Part::Downtimes(downtimes))
    }

    // Whether a member could have been in the game without the bridge seeing them, until the next
    // full member list.
    pub(super) fn in_gap(&self) -> bool {
        self.gap.is_some()
    }

    pub fn uuids(&self) -> impl Iterator<Item = PlayerUuid> {
        self.rows.keys().copied()
    }

    // Those whom a member list, a login, or a chat line showed online in this time before `wall`.
    // The bridge may have missed the logout of the others.
    pub fn shown_online(
        &self,
        within: Duration,
        wall: SystemTime,
    ) -> impl Iterator<Item = PlayerUuid> {
        (self.online.iter())
            .filter(move |(_, seen)| **seen + within >= wall)
            .map(|(uuid, _)| *uuid)
    }

    pub fn has(&self, uuid: PlayerUuid) -> bool {
        self.rows.contains_key(&uuid)
    }

    pub(super) fn finding_online(&self) -> bool {
        !self.finding.is_empty()
    }

    // A slow answer never moves a member's time back.
    fn write(&mut self, uuid: PlayerUuid, at: SystemTime) {
        self.first_listed.remove(uuid);
        if self.rows.get(&uuid).is_some_and(|row| row.at > at) {
            return;
        }
        self.rows.insert(uuid, Seen { uuid, at });
        self.removed.remove(&uuid);
        self.written.insert(uuid);
    }

    pub(super) fn check_again(&mut self) {
        self.check = true;
    }

    fn came_online(&mut self, uuid: PlayerUuid, at: SystemTime) {
        let seen = self.online.entry(uuid).or_insert(at);
        *seen = at.max(*seen);
    }

    fn remove(&mut self, uuid: PlayerUuid) {
        self.first_listed.remove(uuid);
        if self.rows.remove(&uuid).is_some() {
            self.written.remove(&uuid);
            self.removed.insert(uuid);
        }
    }

    fn saved(&mut self) -> Vec<Action> {
        if self.written.is_empty() && self.removed.is_empty() {
            return vec![];
        }
        let written = std::mem::take(&mut self.written)
            .into_iter()
            .filter_map(|uuid| self.rows.get(&uuid).cloned())
            .collect();
        let removed = std::mem::take(&mut self.removed).into_iter().collect();
        vec![Action::Save(Part::LastSeen(RowChanges {
            written,
            removed,
        }))]
    }
}

impl Core {
    // The bridge account is in the game whenever the bridge runs.
    pub(super) fn presence(&self, uuid: PlayerUuid) -> Presence {
        if self.bridge_account.is(uuid) && self.connections.minecraft() {
            return Presence::Online;
        }
        if self.last_seen.online.contains_key(&uuid) {
            return Presence::Online;
        }
        self.last_seen
            .rows
            .get(&uuid)
            .map_or(Presence::NotSeen, |row| Presence::Seen(row.at))
    }

    // Unlike `presence`, which keeps the last state while the bridge is away. The bridge misses each
    // logout while it is off Hypixel or outside the guild, so what it saw before that does not count.
    pub(super) fn sees_online(&self, uuid: PlayerUuid) -> bool {
        if !self.connections.minecraft() {
            return false;
        }
        let LastSeen {
            online, connected, ..
        } = &self.last_seen;
        let current = (online.get(&uuid).zip(connected.as_ref()))
            .is_some_and(|(seen, connected)| seen >= connected);
        self.bridge_account.is(uuid) || (current && !self.bridge_account.outside_guild())
    }

    pub(super) fn last_seen_connected(&mut self, now: Instant) {
        self.last_seen.connected = Some(self.wall_time(now));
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
            Notification::JoinedGuild => {
                if let Some(player) = player {
                    self.missed_logins.joined_or_left(player.uuid);
                }
                return vec![];
            }
            _ => return vec![],
        };
        let Some(player) = player.filter(|player| !self.bridge_account.is(player.uuid)) else {
            return vec![];
        };
        if online {
            self.last_seen.came_online(player.uuid, at);
            self.missed_logins.logged_in(player.uuid, at);
            self.login_seen(player.uuid);
        } else {
            let seen = self.last_seen.online.remove(&player.uuid);
            // The lookup of the line can take longer than the next login.
            if seen.is_none_or(|seen| seen <= at) {
                self.missed_logins.logged_out(player.uuid, at);
            }
            self.logout_seen(player.uuid, at);
        }
        self.last_seen.write(player.uuid, at);
        self.seen_saved()
    }

    // Chat comes often, so it sets no time and the logout or the next member list does.
    // A line can wait for its author's UUID until after their logout or their leave, and then it
    // says nothing.
    pub(super) fn seen_in_chat(&mut self, uuid: PlayerUuid, at: SystemTime) -> Vec<Action> {
        let row = self.last_seen.rows.get(&uuid).map(|row| row.at);
        let left = self.departures.last(uuid);
        if row.max(left).is_some_and(|gone| gone > at) {
            return vec![];
        }
        self.last_seen.came_online(uuid, at);
        self.end_first_listed(uuid)
    }

    // The members with an online dot in a full member list. The bridge account's echoes come
    // often, and it has no row.
    pub(super) fn seen_in_list(&mut self, online: Vec<String>, now: Instant) -> Vec<Action> {
        self.last_seen.online.clear();
        self.last_seen.check = true;
        let at = self.wall_time(now);
        let online: Vec<String> = online
            .into_iter()
            .filter(|player| !self.bridge_account_named(player))
            .collect();
        // Every name waits before the first lookup, so a name that the directory knows saves
        // nothing until the others are found.
        for player in &online {
            self.last_seen.finding.push(player, at);
        }
        let mut actions: Vec<Action> = online
            .iter()
            .flat_map(|player| self.find_uuid_in_background(player, now))
            .collect();
        actions.extend(self.settle_last_seen());
        actions.extend(self.set_first_listed(now));
        actions
    }

    // The open downtime ends at the start, where a gap follows it until the first member list. The
    // first alive_tick saves the change. An open downtime without a clean stop began when the last
    // run was last alive.
    pub(super) fn start_downtime(&mut self, now: Instant) -> Option<Action> {
        let wall = self.wall_time(now);
        let seen = &mut self.last_seen;
        let mut crashed = None;
        if let Some(open) = seen
            .downtimes
            .iter_mut()
            .find(|downtime| downtime.until.is_none())
        {
            open.until = Some(wall);
            crashed = (!open.clean_stop).then_some(open.since);
        }
        seen.gap = Some(wall);
        seen.forget_old_downtimes();
        crashed.map(stops::unexpected_stop)
    }

    // A gap that is open already goes on, whatever began it.
    pub(super) fn start_gap(&mut self, now: Instant) {
        let wall = self.wall_time(now);
        self.last_seen.gap.get_or_insert(wall);
        self.missed_logins.gap();
        self.drop_notifications_command();
    }

    pub(super) fn end_gap(&mut self, now: Instant) {
        let wall = self.wall_time(now);
        let seen = &mut self.last_seen;
        let gap = seen.gap_until(wall);
        seen.gap = None;
        seen.downtimes.extend(gap);
        seen.forget_old_downtimes();
    }

    pub(super) fn alive_tick(&mut self, now: Instant) -> Vec<Action> {
        if (self.last_seen.alive_saved).is_some_and(|saved| now < saved + ALIVE) {
            return vec![];
        }
        let wall = self.wall_time(now);
        vec![self.last_seen.alive(wall, false, now)]
    }

    pub(super) fn stop_downtime(&mut self, now: Instant) -> Action {
        let since = self.wall_time(now);
        self.last_seen.alive(since, true, now)
    }

    // The time since `at` while the bridge could see the guild, which is how long the bridge knows
    // a member was away.
    pub(super) fn away_since(&self, at: SystemTime, now: Instant) -> Duration {
        let wall = self.wall_time(now);
        let mut away = wall.duration_since(at).unwrap_or_default();
        let gap = self.last_seen.gap.map(|since| (since, wall));
        let downtimes = (self.last_seen.downtimes.iter())
            .map(|downtime| (downtime.since, downtime.until.unwrap_or(wall).min(wall)));
        for (since, until) in downtimes.chain(gap) {
            let unseen = until.duration_since(since.max(at));
            away = away.saturating_sub(unseen.unwrap_or_default());
        }
        away
    }

    // Mojang cannot always name a player, and last seen times do without them.
    pub(super) fn seen_found(&mut self, announcement: &Announcement, now: Instant) -> Vec<Action> {
        let found = self.last_seen.finding.collect(announcement);
        if found.is_empty() {
            return vec![];
        }
        for (at, found) in found {
            if let Ok(player) = found {
                self.missed_logins.dot(player.uuid);
                self.last_seen.came_online(player.uuid, at);
                self.last_seen.write(player.uuid, at);
            }
        }
        let mut actions = self.seen_saved();
        actions.extend(self.set_first_listed(now));
        actions
    }

    // A row stays while its member's membership is not known yet.
    pub(super) fn settle_last_seen(&mut self) -> Vec<Action> {
        if !self.last_seen.check || self.member_list_finding() {
            return vec![];
        }
        self.last_seen.check = false;
        let gone: Vec<PlayerUuid> = (self.last_seen.uuids())
            .chain(self.last_seen.first_listed.uuids())
            .filter(|uuid| self.membership(*uuid).may_take_away())
            .collect();
        for uuid in gone {
            self.last_seen.remove(uuid);
        }
        self.seen_saved()
    }

    // One save for each member list read, once its online names are found and the list
    // settled. A change while the list is read waits for the read's save. A first listed time that
    // went does not wait, because after a crash, it would count again.
    fn seen_saved(&mut self) -> Vec<Action> {
        let mut actions = self.last_seen.first_listed.saved();
        if !self.last_seen.check && !self.last_seen.finding_online() {
            actions.extend(self.last_seen.saved());
        }
        actions
    }

    pub(super) fn left_found(&mut self, uuid: PlayerUuid) -> Vec<Action> {
        self.last_seen.online.remove(&uuid);
        self.last_seen.remove(uuid);
        self.missed_logins.joined_or_left(uuid);
        self.seen_saved()
    }
}
