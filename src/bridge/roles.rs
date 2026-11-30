use std::collections::HashMap;
use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::chat_line::{self, ChatLine, ListLine};
use super::{Action, Core, Link};

// A full look at the member list catches changes that guild activity missed.
const ROSTER_REFRESH: Duration = Duration::from_secs(6 * 3600);
const ROSTER_RETRY: Duration = Duration::from_secs(60);

// Which Discord roles and names follow the links; each one is off without its setting.
#[derive(Debug, Clone, Default)]
pub struct RoleSync {
    pub linked: Option<NonZeroU64>,
    pub member: Option<NonZeroU64>,
    pub ranks: Vec<(String, NonZeroU64)>,
    pub nicknames: bool,
}

impl RoleSync {
    fn enabled(&self) -> bool {
        self.linked.is_some() || self.member.is_some() || !self.ranks.is_empty() || self.nicknames
    }

    fn managed(&self) -> impl Iterator<Item = NonZeroU64> + '_ {
        self.linked
            .into_iter()
            .chain(self.member)
            .chain(self.ranks.iter().map(|(_, role)| *role))
    }
}

#[derive(Default)]
pub struct Roster {
    // By lowercase name: the name as Hypixel writes it, and the guild rank if known.
    members: HashMap<String, (String, Option<String>)>,
    // Until the first full list, member and rank roles stay as they are.
    known: bool,
    next_refresh: Option<Instant>,
}

impl Core {
    pub(super) fn roster_on_login(&mut self) {
        self.roster.next_refresh = None;
    }

    pub(super) fn roster_due(&mut self, now: Instant) -> bool {
        let due = self.settings.roles.enabled()
            && self.minecraft_up
            && self.roster.next_refresh.is_none_or(|next| now >= next);
        if due {
            self.roster.next_refresh = Some(now + ROSTER_REFRESH);
        }
        due
    }

    // A refusal or a cut list would look like a guild without members, so the old list stays.
    pub(super) fn roster_failed(&mut self, now: Instant) {
        self.roster.next_refresh = Some(now + ROSTER_RETRY);
    }

    // The member list comes as Hypixel's online list format, rank by rank.
    pub(super) fn roster_received(&mut self, lines: &[&str], now: Instant) -> Vec<Action> {
        let complete = lines.iter().any(|line| {
            matches!(
                chat_line::parse(line),
                Some(ChatLine::List(ListLine::Total(_)))
            )
        });
        if !complete {
            self.roster_failed(now);
            return vec![];
        }
        let mut members = HashMap::new();
        let mut rank = None;
        for line in lines {
            match chat_line::parse(line) {
                Some(ChatLine::List(ListLine::Rank(name))) => rank = Some(name),
                Some(ChatLine::List(ListLine::Members(names))) => {
                    for named in names {
                        let name = named.rsplit(' ').next().unwrap_or(&named).to_string();
                        members.insert(name.to_ascii_lowercase(), (name, rank.clone()));
                    }
                }
                Some(ChatLine::List(ListLine::Name(name))) => self.guild_name = Some(name),
                _ => {}
            }
        }
        self.roster.members = members;
        self.roster.known = true;
        let links: Vec<Link> = self.links.all().to_vec();
        links
            .iter()
            .filter_map(|link| self.sync_link(link))
            .collect()
    }

    // Joins, leaves, kicks, and rank changes come as guild activity, between full lists.
    pub(super) fn roster_activity(&mut self, text: &str, player: &str) -> Vec<Action> {
        let key = player.to_ascii_lowercase();
        if text.ends_with(" joined the guild!") {
            self.roster.members.insert(key, (player.to_string(), None));
        } else if text.ends_with(" left the guild!")
            || text.contains(" was kicked from the guild by ")
        {
            self.roster.members.remove(&key);
        } else if text.contains(" was promoted from ") || text.contains(" was demoted from ") {
            let rank = text
                .rsplit(" to ")
                .next()
                .unwrap_or_default()
                .trim()
                .to_string();
            self.roster
                .members
                .insert(key, (player.to_string(), Some(rank)));
        } else {
            return vec![];
        }
        let link = self.links.of_player(player).cloned();
        link.and_then(|link| self.sync_link(&link))
            .into_iter()
            .collect()
    }

    // The roles that a linked member should have, against the roles that the bridge manages.
    pub(super) fn sync_link(&self, link: &Link) -> Option<Action> {
        let sync = &self.settings.roles;
        if !sync.enabled() {
            return None;
        }
        let entry = self
            .roster
            .members
            .get(&link.minecraft.to_ascii_lowercase());
        let mut add: Vec<NonZeroU64> = sync.linked.into_iter().collect();
        if self.roster.known {
            if entry.is_some() {
                add.extend(sync.member);
            }
            let rank = entry.and_then(|(_, rank)| rank.as_deref());
            add.extend(
                sync.ranks
                    .iter()
                    .filter(|(name, _)| rank.is_some_and(|rank| name.eq_ignore_ascii_case(rank)))
                    .map(|(_, role)| *role),
            );
        }
        let remove: Vec<NonZeroU64> = if self.roster.known {
            sync.managed().filter(|role| !add.contains(role)).collect()
        } else {
            Vec::new()
        };
        let nickname = sync
            .nicknames
            .then(|| entry.map_or_else(|| link.minecraft.clone(), |(name, _)| name.clone()));
        Some(Action::SyncRoles {
            member: link.discord,
            add,
            remove,
            nickname,
        })
    }

    // After /unlink, the member keeps no role that only a link gives.
    pub(super) fn unsync(&self, member: NonZeroU64) -> Option<Action> {
        let sync = &self.settings.roles;
        sync.enabled().then(|| Action::SyncRoles {
            member,
            add: Vec::new(),
            remove: sync.managed().collect(),
            nickname: None,
        })
    }
}
