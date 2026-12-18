use std::collections::HashMap;
use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::chat_line::{self, ChatLine, ListLine, Notification};
use super::directory::{Player, Waiting};
use super::{Action, Core, Link, Part, Settings};

// A full look at the member list catches changes that guild notifications missed.
const ROSTER_REFRESH: Duration = Duration::from_secs(6 * 3600);
const ROSTER_RETRY: Duration = Duration::from_secs(60);

// Each role and the nicknames of role sync are off without their setting.
impl Settings {
    fn role_sync_on(&self) -> bool {
        self.verified_role().is_some()
            || !self.guild_member_roles().is_empty()
            || !self.rank_roles().is_empty()
            || self.sync_nicknames()
            || !self.join_roles().is_empty()
    }

    pub(super) fn managed_roles(&self) -> impl Iterator<Item = NonZeroU64> + '_ {
        self.verified_role()
            .into_iter()
            .chain(self.guild_member_roles().iter().copied())
            .chain(self.rank_roles().iter().map(|(_, role)| *role))
    }
}

#[derive(Default)]
pub struct Roster {
    // By lowercase name, as the member list and the guild notifications give it: the name as
    // Hypixel writes it, and the guild rank if known. The player directory gives each its UUID.
    members: HashMap<String, (String, Option<String>)>,
    // Until the first full list, member and rank roles stay as they are.
    known: bool,
    // The guild's ranks in the list's order.
    ranks: Vec<String>,
    // A settings panel waits for the ranks.
    wanted: bool,
    next_refresh: Option<Instant>,
    // A guild notification about a member whom the directory did not know, so their link's
    // roles wait for the UUID.
    pub(super) finding: Waiting<()>,
    // The join roles that the bridge gave, by UUID, so that it never gives one twice.
    given: Vec<(String, NonZeroU64)>,
}

impl Roster {
    pub fn new(given: Vec<(String, NonZeroU64)>) -> Self {
        Self {
            given,
            ..Self::default()
        }
    }
}

impl Core {
    pub(super) fn roster_on_login(&mut self) {
        self.roster.next_refresh = None;
    }

    pub(super) fn roster_due(&mut self, now: Instant) -> bool {
        // The config panel asks for the list too, for the guild's ranks.
        let due = (self.settings.role_sync_on() || self.roster.wanted || self.auto_link_on())
            && self.connections.minecraft()
            && self.roster.next_refresh.is_none_or(|next| now >= next);
        if due {
            self.roster.next_refresh = Some(now + ROSTER_REFRESH);
        }
        due
    }

    // A refusal or a cut list would look like a guild without members, so the old list stays.
    pub(super) fn roster_failed(&mut self, now: Instant) -> Vec<Action> {
        self.roster.next_refresh = Some(now + ROSTER_RETRY);
        self.members_listed()
    }

    // The member list comes as Hypixel's online list format, rank by rank.
    pub(super) fn roster_received(
        &mut self,
        lines: &[&str],
        online: Vec<String>,
        now: Instant,
    ) -> Vec<Action> {
        let complete = lines.iter().any(|line| {
            matches!(
                chat_line::parse(line),
                Some(ChatLine::List(ListLine::Total(_)))
            )
        });
        if !complete {
            return self.roster_failed(now);
        }
        let mut members = HashMap::new();
        let mut ranks = Vec::new();
        let mut rank = None;
        for line in lines {
            match chat_line::parse(line) {
                Some(ChatLine::List(ListLine::Rank(name))) => {
                    ranks.push(name.clone());
                    rank = Some(name);
                }
                Some(ChatLine::List(ListLine::Members(names))) => {
                    for named in names {
                        let name = named.rsplit(' ').next().unwrap_or(&named).to_string();
                        members.insert(name.to_ascii_lowercase(), (name, rank.clone()));
                    }
                }
                Some(ChatLine::List(ListLine::Name(name))) => self.bridge_account.found_guild(name),
                _ => {}
            }
        }
        self.roster.members = members;
        self.roster.ranks = ranks;
        self.roster.known = true;
        self.roster.wanted = false;
        let mut actions = self.sync_all_links();
        actions.extend(self.show_ranks());
        actions.extend(self.seen_in_list(online, now));
        let mut players: Vec<String> = self
            .roster
            .members
            .values()
            .map(|(name, _)| name.clone())
            .collect();
        players.sort_by_key(|name| name.to_ascii_lowercase());
        actions.extend(self.last_seen_listed(&players, now));
        actions.extend(self.members_listed());
        actions.extend(self.auto_link_queue(players, now));
        actions
    }

    fn sync_all_links(&mut self) -> Vec<Action> {
        let links: Vec<Link> = self.links.all().to_vec();
        self.sync_links(&links, &[])
    }

    pub(super) fn rostered_found(&mut self, player: Option<Player>) -> Vec<Action> {
        let link = player.and_then(|player| self.link_of_uuid(&player.uuid).cloned());
        link.map(|link| self.sync_link(&link)).unwrap_or_default()
    }

    // The listed member under the player's name in the directory, if the directory gives that
    // listed name the same UUID. A name change that the directory missed shows up in the full
    // member list, whose check asks Mojang, and the new name syncs the link again.
    fn roster_entry(&self, uuid: &str) -> Option<&(String, Option<String>)> {
        let name = self.name_of(uuid)?;
        let entry = self.roster.members.get(&name.to_ascii_lowercase())?;
        (self.uuid_of(&entry.0) == Some(uuid)).then_some(entry)
    }

    // Joins, leaves, kicks, and rank changes come as guild notifications, between full lists.
    pub(super) fn roster_notification(
        &mut self,
        kind: Notification,
        text: &str,
        player: &str,
        now: Instant,
    ) -> Vec<Action> {
        let key = player.to_ascii_lowercase();
        match kind {
            Notification::JoinedGuild => {
                self.roster.members.insert(key, (player.to_string(), None));
                if self.link_of_player(player).is_none() {
                    return self.auto_link_queue(vec![player.to_string()], now);
                }
            }
            Notification::LeftGuild | Notification::Kicked => {
                self.roster.members.remove(&key);
            }
            Notification::Promoted | Notification::Demoted => {
                let rank = text
                    .rsplit(" to ")
                    .next()
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                self.roster
                    .members
                    .insert(key, (player.to_string(), Some(rank)));
            }
            _ => return vec![],
        }
        if self.uuid_of(player).is_none() {
            if !self.settings.role_sync_on() {
                return vec![];
            }
            self.roster.finding.push(player, ());
            return self.find_uuid(player, now);
        }
        let link = self.link_of_player(player).cloned();
        link.map(|link| self.sync_link(&link)).unwrap_or_default()
    }

    pub(super) fn sync_link(&mut self, link: &Link) -> Vec<Action> {
        self.sync_links(std::slice::from_ref(link), &[])
    }

    // The role syncs of the links, with roles that the bridge no longer manages taken too, and
    // one save of the given join roles if they changed.
    fn sync_links(&mut self, links: &[Link], dropped: &[NonZeroU64]) -> Vec<Action> {
        let before = self.roster.given.clone();
        let mut actions: Vec<Action> = links
            .iter()
            .filter_map(|link| self.link_sync(link, dropped))
            .collect();
        if self.roster.given != before {
            actions.push(self.save_given_join_roles());
        }
        actions
    }

    // The roles that a linked member should have, against the roles that the bridge manages.
    // A join role goes to a member in the guild only once, and leaves with them.
    fn link_sync(&mut self, link: &Link, dropped: &[NonZeroU64]) -> Option<Action> {
        if !self.settings.role_sync_on() {
            return (!dropped.is_empty()).then(|| Action::SyncRoles {
                channel: None,
                member: link.discord,
                add: Vec::new(),
                remove: dropped.to_vec(),
                nickname: None,
            });
        }
        let entry = self.roster_entry(&link.uuid).cloned();
        let sync = &self.settings;
        let mut add: Vec<NonZeroU64> = sync.verified_role().into_iter().collect();
        let mut remove = Vec::new();
        if self.roster.known {
            if entry.is_some() {
                add.extend(sync.guild_member_roles());
            }
            let rank = entry.as_ref().and_then(|(_, rank)| rank.as_deref());
            add.extend(
                sync.rank_roles()
                    .iter()
                    .filter(|(name, _)| rank.is_some_and(|rank| name.eq_ignore_ascii_case(rank)))
                    .map(|(_, role)| *role),
            );
            remove.extend(sync.managed_roles().filter(|role| !add.contains(role)));
            if entry.is_some() {
                add.extend(self.give_join_roles(&link.uuid));
            } else if self.forget_join_roles(&link.uuid) {
                remove.extend(self.settings.join_roles());
            }
        }
        remove.extend(dropped.iter().filter(|role| !add.contains(role)));
        let nickname = self
            .settings
            .sync_nicknames()
            .then(|| entry.map_or_else(|| self.link_name(link).to_string(), |(name, _)| name));
        Some(Action::SyncRoles {
            channel: None,
            member: link.discord,
            add,
            remove,
            nickname,
        })
    }

    fn give_join_roles(&mut self, uuid: &str) -> Vec<NonZeroU64> {
        let given = &self.roster.given;
        let new: Vec<NonZeroU64> = self
            .settings
            .join_roles()
            .iter()
            .copied()
            .filter(|role| {
                !given
                    .iter()
                    .any(|(owner, had)| owner == uuid && had == role)
            })
            .collect();
        self.roster
            .given
            .extend(new.iter().map(|role| (uuid.to_string(), *role)));
        new
    }

    // Whether the bridge had given the player join roles.
    fn forget_join_roles(&mut self, uuid: &str) -> bool {
        let before = self.roster.given.len();
        self.roster.given.retain(|(owner, _)| owner != uuid);
        self.roster.given.len() != before
    }

    fn save_given_join_roles(&self) -> Action {
        Action::Save(Part::GivenJoinRoles(self.roster.given.clone()))
    }

    pub(super) fn roster_ranks(&self) -> Vec<String> {
        self.roster.ranks.clone()
    }

    // Each member's name as Hypixel writes it, and their guild rank if known.
    pub(super) fn roster_members(&self) -> impl Iterator<Item = &(String, Option<String>)> {
        self.roster.members.values()
    }

    // By rank from highest to lowest, and by name within a rank. A member who joined after the
    // list has no known rank, so they come last.
    pub(super) fn roster_by_rank(&self) -> Vec<&(String, Option<String>)> {
        let ranks = &self.roster.ranks;
        let order = |rank: &Option<String>| {
            rank.as_ref()
                .and_then(|rank| ranks.iter().position(|known| known == rank))
                .unwrap_or(ranks.len())
        };
        let mut members: Vec<&(String, Option<String>)> = self.roster.members.values().collect();
        members.sort_by_key(|(name, rank)| (order(rank), name.to_ascii_lowercase()));
        members
    }

    // The guild rank of a listed member, if known.
    pub(super) fn roster_rank(&self, uuid: &str) -> Option<&str> {
        self.roster_entry(uuid)?.1.as_deref()
    }

    // None until the first full member list.
    pub(super) fn roster_lists(&self, uuid: &str) -> Option<bool> {
        self.roster.known.then(|| self.roster_entry(uuid).is_some())
    }

    pub(super) fn roster_known(&self) -> bool {
        self.roster.known
    }

    pub(super) fn want_roster(&mut self) {
        if !self.roster.known {
            self.roster.wanted = true;
        }
    }

    // After a role sync setting changes, roles that the bridge no longer manages leave too.
    pub(super) fn resync_all(&mut self, dropped: &[NonZeroU64]) -> Vec<Action> {
        let links: Vec<Link> = self.links.all().to_vec();
        self.sync_links(&links, dropped)
    }

    // After /unlink, the member keeps no role that only a link gives. The UUID's join roles
    // go too, so a replaced link is unsynced before the new link syncs, which then gets them.
    pub(super) fn unsync(&mut self, link: &Link) -> Vec<Action> {
        if !self.settings.role_sync_on() {
            return Vec::new();
        }
        let forgot = self.forget_join_roles(&link.uuid);
        let mut remove: Vec<NonZeroU64> = self.settings.managed_roles().collect();
        if forgot {
            remove.extend(self.settings.join_roles());
        }
        let mut actions = vec![Action::SyncRoles {
            channel: None,
            member: link.discord,
            add: Vec::new(),
            remove,
            nickname: None,
        }];
        if forgot {
            actions.push(self.save_given_join_roles());
        }
        actions
    }
}
