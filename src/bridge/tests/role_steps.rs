// What can happen in a role sequence, and what the bridge has set and saved.
use std::collections::BTreeSet;

use super::roles::{EVENTS, JOIN, MEMBER, OFFICER, PLAIN, VERIFIED, role, synced_settings};
use super::*;

pub(super) const NEW_VERIFIED: u64 = 40;
pub(super) const HIGHEST: i64 = 100;
pub(super) const MEMBERS: [u64; 2] = [7, 8];
pub(super) const PLAYERS: [&str; 2] = ["Steve", "Alex"];
pub(super) const POSITIONS: [(u64, i64); 7] = [
    (VERIFIED, 10),
    (MEMBER, 20),
    (OFFICER, 30),
    (PLAIN, 40),
    (EVENTS, 50),
    (JOIN, 60),
    (NEW_VERIFIED, 70),
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Place {
    Outside,
    // In the guild since a join line, with a rank that only the next member list shows.
    New,
    Member,
    Officer,
}

// A change that a crash can cut short.
#[derive(Debug, Clone, Copy)]
pub(super) enum Change {
    Link { member: usize, player: usize },
    Unlink { member: usize },
    // A player outside joins. One inside leaves, or changes the rank.
    Guild { player: usize, leaves: bool },
}

#[derive(Debug, Clone)]
pub(super) enum Step {
    // Discord answers the next role job. Each bit is a role of POSITIONS that it does not change.
    Answer { failed: u8, refused: u8 },
    Change(Change),
    // The bridge crashes after it did this many actions of the change.
    Crash(Change, usize),
    Verified(Option<u64>),
    GuildRoles(Vec<u64>),
    JoinRoles(Vec<u64>),
    Stop,
    Access { manage_roles: bool, top: i64 },
    FirstList,
    Relist([Option<Place>; 2]),
    Restart,
    // The member leaves the Discord server, or comes back, which Discord tells the bridge only
    // with the Server Members intent.
    Server { member: usize, seen: bool },
}

#[derive(Debug, Clone)]
pub(super) struct SyncedRoles {
    pub verified: Option<u64>,
    pub guild: Vec<u64>,
    pub join: Vec<u64>,
    pub ranks: bool,
}

impl SyncedRoles {
    pub(super) fn settings(&self) -> Settings {
        let roles = |ids: &[u64]| ids.iter().map(|&id| role(id)).collect();
        let (settings, _) = synced_settings();
        let settings = settings
            .with_sync_nicknames(false)
            .with_verified_role(self.verified.map(role))
            .with_guild_member_roles(roles(&self.guild))
            .with_join_roles(roles(&self.join));
        if self.ranks {
            settings
        } else {
            settings.with_rank_roles(vec![])
        }
    }

    pub(super) fn current(&self) -> BTreeSet<u64> {
        let ranks: &[u64] = if self.ranks { &[OFFICER, PLAIN] } else { &[] };
        (self.verified.iter().chain(&self.guild))
            .chain(&self.join)
            .chain(ranks)
            .copied()
            .collect()
    }

    pub(super) fn wanted(&self, place: Place) -> BTreeSet<u64> {
        let mut wanted: BTreeSet<u64> = self.verified.into_iter().collect();
        if place != Place::Outside {
            wanted.extend(self.guild.iter().chain(&self.join));
        }
        match place {
            Place::Member if self.ranks => wanted.insert(PLAIN),
            Place::Officer if self.ranks => wanted.insert(OFFICER),
            _ => false,
        };
        wanted
    }
}

// What the database holds.
#[derive(Debug, Clone, Default)]
pub(super) struct Saved {
    pub links: Vec<Link>,
    pub given: Vec<(PlayerUuid, NonZeroU64)>,
    pub waiting: WaitingRemovals,
}

impl Saved {
    pub(super) fn leaves(&self, member: u64, id: u64) -> bool {
        (self.waiting.members.iter())
            .any(|(of, roles, _)| of.get() == member && roles.contains(&role(id)))
    }
}
