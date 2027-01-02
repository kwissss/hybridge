use std::collections::{HashMap, HashSet};
use std::time::{Instant, SystemTime};

use super::chat_line::Chat;
use super::discord_text::OutsideText;
use super::{Core, PlayerUuid};

// One missing guild notification can be Hypixel's fault, or a member who hides their online status.
const ENOUGH: usize = 3;

// The logins that Hypixel did not announce to the bridge account. Hypixel never shows whether its
// guild join and leave notifications are on, so only these tell that they are off.
#[derive(Default)]
pub(super) struct MissedLogins {
    guild: Option<OutsideText>,
    // The members in the last full list whose UUID was known then, without those who left or joined
    // again since. Nobody counts before the first list after a gap.
    listed: HashSet<PlayerUuid>,
    // Whom the bridge has as offline, each since that list or since their logout.
    offline: HashMap<PlayerUuid, SystemTime>,
    // Those of the time right before that list, whose online members can get their UUID later.
    before: HashSet<PlayerUuid>,
    noticed: Option<SystemTime>,
    missed: HashSet<PlayerUuid>,
}

impl MissedLogins {
    pub(super) fn enough(&self) -> bool {
        self.missed.len() >= ENOUGH
    }

    pub(super) fn start_over(&mut self) {
        self.missed.clear();
        self.before.clear();
    }

    // Any guild notification of a login or a logout shows that the notifications are on. A line or a list from before
    // it can still wait for a UUID.
    pub(super) fn noticed(&mut self, at: SystemTime) {
        self.start_over();
        self.noticed = Some(at);
    }

    pub(super) fn gap(&mut self) {
        self.listed.clear();
        self.offline.clear();
        self.before.clear();
    }

    pub(super) fn logged_in(&mut self, uuid: PlayerUuid, at: SystemTime) {
        (self.offline).retain(|member, since| *member != uuid || *since > at);
    }

    pub(super) fn logged_out(&mut self, uuid: PlayerUuid, at: SystemTime) {
        if self.listed.contains(&uuid) {
            self.offline.insert(uuid, at);
        }
    }

    pub(super) fn joined_or_left(&mut self, uuid: PlayerUuid) {
        self.listed.remove(&uuid);
        self.offline.remove(&uuid);
        self.before.remove(&uuid);
    }

    pub(super) fn wrote(&mut self, uuid: PlayerUuid, chat: Chat, at: SystemTime) {
        if self.offline.get(&uuid).is_none_or(|since| *since > at) {
            return;
        }
        self.offline.remove(&uuid);
        if chat == Chat::Guild && self.noticed.is_none_or(|noticed| at >= noticed) {
            self.missed.insert(uuid);
        }
    }

    // An online dot of the last full list.
    pub(super) fn dot(&mut self, uuid: PlayerUuid) {
        if self.before.contains(&uuid) {
            self.missed.insert(uuid);
        }
    }
}

impl Core {
    // A full member list came, and `dot` follows for each online member whose UUID is known.
    pub(super) fn logins_listed(&mut self, online: &[String], now: Instant) {
        let at = self.wall_time(now);
        let online_uuids: HashSet<PlayerUuid> = online
            .iter()
            .filter_map(|name| self.uuid_of(name))
            .collect();
        let listed: HashSet<PlayerUuid> = (self.listed_members().into_iter())
            .filter_map(|member| member.uuid)
            .filter(|uuid| !self.bridge_account.is(*uuid))
            .collect();
        let guild = self.shown_guild.name().cloned();
        let logins = &mut self.missed_logins;
        let before = std::mem::take(&mut logins.offline);
        logins.before = before.into_keys().collect();
        if logins.guild != guild {
            logins.start_over();
            logins.guild = guild;
        }
        logins.offline = (listed.iter())
            .filter(|uuid| !online_uuids.contains(uuid))
            .map(|uuid| (*uuid, at))
            .collect();
        logins.listed = listed;
    }
}
