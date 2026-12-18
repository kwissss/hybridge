use std::collections::HashMap;
use std::time::{Duration, Instant};

use super::chat_line::{self, ChatLine, ListLine, Notification};
use super::directory::{Announcement, Player, Waiting};
use super::guild_ranks::GuildRanks;
use super::{Action, Core};

// A full look at the member list catches changes that guild notifications missed.
const REFRESH: Duration = Duration::from_secs(6 * 3600);
const RETRY: Duration = Duration::from_secs(60);

// What a feature asks of the member list.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum ListWanted {
    // Any list that the bridge read, or the first one.
    Any,
    // A list read after the request.
    Fresh,
}

// What the member list tells the features that read it.
pub(super) enum ListAnnouncement {
    // A full list came, with the names that had an online dot and the guild's name.
    Listed {
        online: Vec<String>,
        guild: Option<String>,
    },
    // Hypixel did not show the list, so the old one stays.
    Failed,
    // A player joined the guild between full lists, by the name of the guild notification.
    Joined(String),
    // The member with this UUID joined, left, or got a rank, or a pending name got its UUID.
    Changed(String),
    // Every pending name that the member list asked the player directory for has an answer,
    // a UUID or none.
    Settled,
}

// A listed member as the features read them.
pub(super) struct Member<'a> {
    // None while the listed name is pending.
    pub uuid: Option<&'a str>,
    // The player directory's name for the UUID, or the listed name while pending.
    pub name: &'a str,
    pub rank: Option<&'a str>,
}

#[derive(Default)]
pub(super) struct MemberList {
    // By UUID, with the guild rank if known.
    members: HashMap<String, Option<String>>,
    // By lowercase name, the listed names that the player directory cannot turn into a UUID
    // yet, with the name as listed and the guild rank if known.
    pending: HashMap<String, (String, Option<String>)>,
    // The pending names whose lookup has not answered yet.
    finding: Waiting<()>,
    // Members who left while the player directory did not know their name.
    leaving: Waiting<()>,
    // Until the first full list, member and rank roles stay as they are.
    known: bool,
    ranks: GuildRanks,
    // A feature waits for the first list.
    wanted: bool,
    reading: bool,
    next_refresh: Option<Instant>,
}

impl MemberList {
    pub(super) fn has(&self, uuid: &str) -> bool {
        self.members.contains_key(uuid)
    }

    // Names whose UUID the player directory did not give, or has not given yet.
    pub(super) fn has_pending(&self) -> bool {
        !self.pending.is_empty()
    }
}

impl Core {
    pub(super) fn member_list_on_login(&mut self) {
        self.member_list.next_refresh = None;
    }

    // The config panel asks for the list too, for the guild's ranks.
    pub(super) fn member_list_tick(&mut self, now: Instant) {
        let list = &self.member_list;
        let due = (self.settings.role_sync_on() || list.wanted || self.auto_link_on())
            && self.connections.minecraft()
            && list.next_refresh.is_none_or(|next| now >= next);
        if due {
            self.member_list.next_refresh = Some(now + REFRESH);
            self.read_member_list();
        }
    }

    // A fresh request joins a read that is already on its way.
    pub(super) fn want_member_list(&mut self, wanted: ListWanted) {
        match wanted {
            ListWanted::Any => self.member_list.wanted |= !self.member_list.known,
            ListWanted::Fresh if !self.member_list.reading => self.read_member_list(),
            ListWanted::Fresh => {}
        }
    }

    fn read_member_list(&mut self) {
        self.member_list.reading = true;
        self.query_member_list();
    }

    // A refusal or a cut list would look like a guild without members, so the old list stays.
    pub(super) fn member_list_failed(&mut self, now: Instant) -> Vec<Action> {
        self.member_list.reading = false;
        self.member_list.next_refresh = Some(now + RETRY);
        self.list_announced(ListAnnouncement::Failed, now)
    }

    // The member list comes as Hypixel's online list format, rank by rank.
    pub(super) fn member_list_read(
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
            return self.member_list_failed(now);
        }
        let mut members = HashMap::new();
        let mut pending = HashMap::new();
        let mut ranks = Vec::new();
        let mut rank = None;
        let mut guild = None;
        for line in lines {
            match chat_line::parse(line) {
                Some(ChatLine::List(ListLine::Rank(name))) => {
                    ranks.push(name.clone());
                    rank = Some(name);
                }
                Some(ChatLine::List(ListLine::Members(names))) => {
                    for named in names {
                        let name = named.rsplit(' ').next().unwrap_or(&named).to_string();
                        match self.uuid_of(&name) {
                            Some(uuid) => {
                                members.insert(uuid.to_string(), rank.clone());
                            }
                            None => {
                                pending.insert(name.to_ascii_lowercase(), (name, rank.clone()));
                            }
                        }
                    }
                }
                Some(ChatLine::List(ListLine::Name(name))) => guild = Some(name),
                _ => {}
            }
        }
        let list = &mut self.member_list;
        list.members = members;
        list.ranks = GuildRanks::new(ranks);
        list.known = true;
        list.wanted = false;
        list.reading = false;
        let mut names: Vec<String> = pending.values().map(|(name, _)| name.clone()).collect();
        names.sort_by_key(|name| name.to_ascii_lowercase());
        list.pending = pending;
        let mut actions = Vec::new();
        for name in names {
            self.member_list.finding.push(&name, ());
            actions.extend(self.find_uuid(&name, now));
        }
        actions.extend(self.list_announced(ListAnnouncement::Listed { online, guild }, now));
        actions
    }

    // Joins, leaves, kicks, and rank changes come as guild notifications, between full lists.
    pub(super) fn member_list_notification(
        &mut self,
        kind: Notification,
        text: &str,
        player: &str,
        now: Instant,
    ) -> Vec<Action> {
        let rank = match kind {
            Notification::JoinedGuild => None,
            Notification::Promoted | Notification::Demoted => Some(
                text.rsplit(" to ")
                    .next()
                    .unwrap_or_default()
                    .trim()
                    .to_string(),
            ),
            Notification::LeftGuild | Notification::Kicked => {
                return self.member_left(player, now);
            }
            _ => return vec![],
        };
        let mut actions = Vec::new();
        if kind == Notification::JoinedGuild {
            actions.extend(self.list_announced(ListAnnouncement::Joined(player.into()), now));
        }
        let Some(uuid) = self.uuid_of(player).map(String::from) else {
            let key = player.to_ascii_lowercase();
            self.member_list
                .pending
                .insert(key, (player.to_string(), rank));
            self.member_list.finding.push(player, ());
            actions.extend(self.find_uuid(player, now));
            return actions;
        };
        self.member_list.members.insert(uuid.clone(), rank);
        actions.extend(self.list_announced(ListAnnouncement::Changed(uuid), now));
        actions
    }

    fn member_left(&mut self, player: &str, now: Instant) -> Vec<Action> {
        self.member_list
            .pending
            .remove(&player.to_ascii_lowercase());
        let Some(uuid) = self.uuid_of(player).map(String::from) else {
            self.member_list.leaving.push(player, ());
            return self.find_uuid(player, now);
        };
        self.member_list.members.remove(&uuid);
        self.list_announced(ListAnnouncement::Changed(uuid), now)
    }

    // A pending name moves to its UUID, whichever feature asked the player directory.
    pub(super) fn member_list_found(
        &mut self,
        announcement: &Announcement,
        now: Instant,
    ) -> Vec<Action> {
        let answered = !self.member_list.finding.collect(announcement).is_empty();
        let mut actions = Vec::new();
        for ((), found) in self.member_list.leaving.collect(announcement) {
            if let Ok(player) = found
                && self.member_list.members.remove(&player.uuid).is_some()
            {
                actions.extend(self.list_announced(ListAnnouncement::Changed(player.uuid), now));
            }
        }
        if let Ok(player) = &announcement.answer {
            actions.extend(self.member_list_named(player, now));
        }
        if answered && self.member_list.finding.is_empty() {
            actions.extend(self.list_announced(ListAnnouncement::Settled, now));
        }
        actions
    }

    // The player directory now gives a pending name its UUID.
    pub(super) fn member_list_named(&mut self, player: &Player, now: Instant) -> Vec<Action> {
        let key = player.name.to_ascii_lowercase();
        let Some((_, rank)) = self.member_list.pending.remove(&key) else {
            return vec![];
        };
        let uuid = player.uuid.clone();
        self.member_list.members.insert(uuid.clone(), rank);
        self.list_announced(ListAnnouncement::Changed(uuid), now)
    }

    // Until the first full list, no member counts as listed or not.
    pub(super) fn member_list_known(&self) -> bool {
        self.member_list.known
    }

    // Lookups of pending names that have not answered yet.
    pub(super) fn member_list_finding(&self) -> bool {
        !self.member_list.finding.is_empty()
    }

    pub(super) fn guild_ranks(&self) -> &GuildRanks {
        &self.member_list.ranks
    }

    // None until the first full member list.
    pub(super) fn listed(&self, uuid: &str) -> Option<bool> {
        self.member_list.known.then(|| self.member_list.has(uuid))
    }

    // The guild rank of a listed member, if known.
    pub(super) fn listed_rank(&self, uuid: &str) -> Option<&str> {
        self.member_list.members.get(uuid)?.as_deref()
    }

    // The guild rank of a listed member by a name from input, such as a pick on a page.
    pub(super) fn listed_rank_of(&self, player: &str) -> Option<&str> {
        match self.uuid_of(player) {
            Some(uuid) => self.listed_rank(uuid),
            None => self
                .member_list
                .pending
                .get(&player.to_ascii_lowercase())?
                .1
                .as_deref(),
        }
    }

    pub(super) fn listed_members(&self) -> Vec<Member<'_>> {
        let list = &self.member_list;
        let members = list.members.iter().map(|(uuid, rank)| Member {
            uuid: Some(uuid),
            name: self.shown_name(uuid),
            rank: rank.as_deref(),
        });
        let pending = list.pending.values().map(|(name, rank)| Member {
            uuid: None,
            name,
            rank: rank.as_deref(),
        });
        members.chain(pending).collect()
    }

    // By rank from highest to lowest, and by name within a rank. A member who joined after the
    // list has no known rank, so they come last.
    pub(super) fn members_by_rank(&self) -> Vec<Member<'_>> {
        let ranks = &self.member_list.ranks;
        let mut members = self.listed_members();
        members.sort_by_key(|member| (ranks.order(member.rank), member.name.to_ascii_lowercase()));
        members
    }
}
