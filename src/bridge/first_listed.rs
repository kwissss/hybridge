use std::collections::{BTreeSet, HashMap};
use std::time::{Instant, SystemTime};

use super::last_seen::Presence;
use super::member_list::Membership;
use super::{Action, Core, Part, PlayerUuid, RowChanges};

// When a member list first had a member whom the bridge has not seen in the game since. The purge
// judges the time since then, so a time that is too old can kick an active member.
#[derive(Debug, Clone, PartialEq)]
pub struct FirstListed {
    pub uuid: PlayerUuid,
    pub at: SystemTime,
}

#[derive(Default)]
pub(super) struct FirstListedTimes {
    rows: HashMap<PlayerUuid, SystemTime>,
    // Since the last save.
    changed: BTreeSet<PlayerUuid>,
    // The listed members who get a time if they have none once the lookups of the list end,
    // because an open lookup can show that one of them is online.
    due: BTreeSet<PlayerUuid>,
}

impl FirstListedTimes {
    pub(super) fn new(rows: Vec<FirstListed>) -> Self {
        Self {
            rows: rows.into_iter().map(|row| (row.uuid, row.at)).collect(),
            ..Self::default()
        }
    }

    pub(super) fn uuids(&self) -> impl Iterator<Item = PlayerUuid> {
        self.rows.keys().copied()
    }

    pub(super) fn has(&self, uuid: PlayerUuid) -> bool {
        self.rows.contains_key(&uuid)
    }

    pub(super) fn oldest(&self) -> Option<SystemTime> {
        self.rows.values().min().copied()
    }

    pub(super) fn remove(&mut self, uuid: PlayerUuid) {
        self.due.remove(&uuid);
        if self.rows.remove(&uuid).is_some() {
            self.changed.insert(uuid);
        }
    }

    pub(super) fn saved(&mut self) -> Vec<Action> {
        if self.changed.is_empty() {
            return vec![];
        }
        let (mut written, mut removed) = (Vec::new(), Vec::new());
        for uuid in std::mem::take(&mut self.changed) {
            match self.rows.get(&uuid) {
                Some(at) => written.push(FirstListed { uuid, at: *at }),
                None => removed.push(uuid),
            }
        }
        vec![Action::Save(Part::FirstListed(RowChanges {
            written,
            removed,
        }))]
    }
}

impl Core {
    pub(super) fn first_listed(&self, uuid: PlayerUuid) -> Option<SystemTime> {
        self.last_seen.first_listed.rows.get(&uuid).copied()
    }

    // Before the list's online names are looked up. A member whom the list before this one did not
    // have joined again or logged in under a new name since, and the bridge missed it.
    pub(super) fn first_listed_due(&mut self) {
        let listed: Vec<PlayerUuid> = (self.listed_members().into_iter())
            .filter_map(|member| member.uuid)
            .filter(|uuid| !self.bridge_account.is(*uuid))
            .collect();
        let returned: Vec<PlayerUuid> = (listed.iter())
            .filter(|uuid| self.kept_guild_lacks(**uuid))
            .copied()
            .collect();
        let times = &mut self.last_seen.first_listed;
        for uuid in returned {
            times.remove(uuid);
        }
        times.due = listed.into_iter().collect();
    }

    // A player with a time keeps the name that they had then, so a listed name that needed a
    // lookup is a new one, which Hypixel shows only after a login.
    pub(super) fn first_listed_named(&mut self, uuid: PlayerUuid, now: Instant) -> Vec<Action> {
        let times = &mut self.last_seen.first_listed;
        times.remove(uuid);
        times.due.insert(uuid);
        self.set_first_listed(now)
    }

    pub(super) fn set_first_listed(&mut self, now: Instant) -> Vec<Action> {
        if !self.member_list_finding()
            && !self.last_seen.finding_online()
            && !self.guild_unconfirmed()
        {
            let at = self.wall_time(now);
            for uuid in std::mem::take(&mut self.last_seen.first_listed.due) {
                if self.membership(uuid) == Membership::In
                    && matches!(self.presence(uuid), Presence::NotSeen)
                    && !self.last_seen.first_listed.has(uuid)
                {
                    let times = &mut self.last_seen.first_listed;
                    times.rows.insert(uuid, at);
                    times.changed.insert(uuid);
                }
            }
        }
        self.last_seen.first_listed.saved()
    }

    // Something other than a member list shows the player in the game, or that they came back to
    // the guild or have a new name.
    pub(super) fn end_first_listed(&mut self, uuid: PlayerUuid) -> Vec<Action> {
        self.last_seen.first_listed.remove(uuid);
        self.last_seen.first_listed.saved()
    }
}
