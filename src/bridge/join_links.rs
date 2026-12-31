use std::collections::VecDeque;
use std::num::NonZeroU64;
use std::time::{Duration, Instant, SystemTime};

use super::asking::Asking;
use super::cards::GREEN;
use super::member_list::Membership;
use super::member_searches::discord_username;
use super::questions::{Question, Read};
use super::{Action, Card, CardHead, Cause, Core, Link, MemberSearch, Part, PlayerUuid};

const NAME_KEPT: Duration = Duration::from_secs(7 * 24 * 3600);

// Without the Server Members intent Discord does not tell the bot who joins the server.
const SEARCHES_EVERY: Duration = Duration::from_secs(3600);

// A guild member whose Hypixel profile named this Discord username when they joined the guild.
#[derive(Debug, Clone, PartialEq)]
pub struct JoinLink {
    pub uuid: PlayerUuid,
    pub username: String,
    pub until: SystemTime,
}

#[derive(Default)]
pub struct JoinLinks {
    names: Vec<JoinLink>,
    // The reads of the profiles of players who joined, each with the end of the 7 days.
    reading: Asking<SystemTime>,
    // The setting counts from this guild notification on, because Mojang can name a player who
    // joined before it was turned on.
    first_line: u64,
    searches: Searches,
    // A full member list came since the start, the last lost Minecraft connection, and the last
    // time that Hypixel showed the bridge account outside a guild. An older one can show a player
    // who left unseen, so until then no search goes out and no stored name makes a link.
    listed: bool,
}

// The searches of the server for the stored names, one at a time.
#[derive(Default)]
struct Searches {
    waiting: VecDeque<String>,
    current: Option<String>,
    // The answer of the current search counts for nobody.
    ended: bool,
    // Without a time, the round starts as soon as a full member list came and the bot's access is
    // known.
    next_round: Option<Instant>,
}

impl JoinLinks {
    pub(super) fn new(names: Vec<JoinLink>) -> Self {
        Self {
            names,
            ..Self::default()
        }
    }

    // The current search still gets its answer. Another search for the same name waits for that
    // one, or it would take the old answer for its own.
    pub(super) fn end_searches(&mut self) {
        let current = self.searches.current.take();
        self.searches = Searches {
            ended: current.is_some(),
            current,
            ..Searches::default()
        };
    }

    pub(super) fn list_came(&mut self) {
        self.listed = true;
    }

    // The next full list starts a new round, which also searches again for the name of a search that
    // runs now.
    pub(super) fn wait_for_list(&mut self) {
        self.listed = false;
        self.end_searches();
    }

    // An answer from the old server never comes this far, so nothing waits for it.
    pub(super) fn forget_searches(&mut self) {
        self.searches = Searches::default();
    }

    fn forget_names(&mut self, goes: impl Fn(&JoinLink) -> bool) -> Option<Action> {
        let before = self.names.len();
        self.names.retain(|name| !goes(name));
        (self.names.len() < before).then(|| self.save())
    }

    fn save(&self) -> Action {
        Action::Save(Part::JoinLinks(self.names.clone()))
    }
}

impl Searches {
    fn add(&mut self, username: &str) {
        let runs = !self.ended && self.current.as_deref() == Some(username);
        if !runs && !self.waiting.iter().any(|waiting| waiting == username) {
            self.waiting.push_back(username.into());
        }
    }
}

impl Core {
    // The join line is the only thing that sends a read, and a failed one gets no second try.
    pub(super) fn read_joined_profile(
        &mut self,
        uuid: PlayerUuid,
        joined: SystemTime,
        line: u64,
        now: Instant,
    ) -> Vec<Action> {
        // The player left before, also when the bridge missed that line.
        let mut actions = Vec::from_iter(self.forget_join_name(uuid));
        if self.settings.auto_link()
            && line >= self.join_links.first_line
            && self.settings.lookups()
            && self.can_auto_link(uuid)
        {
            self.join_links.reading.push(uuid, joined + NAME_KEPT);
            let cause = Cause::GuildJoin(self.named_player(uuid));
            actions.extend(self.ask_hypixel(Question::DiscordName(uuid), cause, now));
        }
        actions
    }

    fn can_auto_link(&self, uuid: PlayerUuid) -> bool {
        self.link_of_uuid(uuid).is_none()
            && self.bans.of(uuid).is_none()
            && !self.bridge_account.is(uuid)
    }

    // The tick of the same event sends the search, so the name is saved before it.
    pub(super) fn joined_profile_read(
        &mut self,
        uuid: PlayerUuid,
        read: &Result<Read<Option<String>>, String>,
    ) -> Option<Action> {
        let until = self.join_links.reading.collect(uuid).pop()?;
        let named = read.as_ref().ok()?.found.as_deref()?;
        let username = discord_username(named)?;
        if !self.can_auto_link(uuid) || self.surely_left(uuid) {
            return None;
        }
        self.join_links.searches.add(&username);
        self.join_links.names.push(JoinLink {
            uuid,
            username,
            until,
        });
        Some(self.join_links.save())
    }

    // The answers of a read and a search on their way find nothing that waits for them. The tick
    // of the same event removes the names of a setting that is off.
    pub(super) fn auto_link_changed(&mut self) {
        self.join_links.reading = Asking::default();
        self.join_links.first_line = self.notifications.next;
        self.join_links.end_searches();
    }

    pub(super) fn forget_join_name(&mut self, uuid: PlayerUuid) -> Option<Action> {
        self.join_links.reading.collect(uuid);
        self.join_links.forget_names(|name| name.uuid == uuid)
    }

    pub(super) fn join_names_outside(&mut self) -> Option<Action> {
        let outside: Vec<PlayerUuid> = (self.join_links.names.iter())
            .map(|name| name.uuid)
            .filter(|uuid| self.surely_left(*uuid))
            .collect();
        (self.join_links).forget_names(|name| outside.contains(&name.uuid))
    }

    pub(super) fn join_links_tick(&mut self, now: Instant) -> Vec<Action> {
        let on = self.settings.auto_link();
        let time = self.wall_time(now);
        let ended = (self.join_links).forget_names(|name| !on || name.until <= time);
        let search = self.next_join_search(now);
        ended.into_iter().chain(search).collect()
    }

    fn next_join_search(&mut self, now: Instant) -> Option<Action> {
        if !self.join_links.listed || !self.access().known() {
            return None;
        }
        // A listed name without a UUID can be the new name of a player with a stored name.
        let settled = !self.member_list_finding();
        let JoinLinks {
            names, searches, ..
        } = &mut self.join_links;
        if settled && searches.next_round.is_none_or(|at| now >= at) {
            searches.next_round = Some(now + SEARCHES_EVERY);
            for name in names {
                searches.add(&name.username);
            }
        }
        while self.join_links.searches.current.is_none() {
            let username = self.join_links.searches.waiting.pop_front()?;
            let wanted = (self.join_links.names.iter())
                .any(|name| name.username == username && self.can_link_member(name.uuid));
            if wanted {
                self.join_links.searches.current = Some(username.clone());
                return Some(Action::FindMember {
                    server: None,
                    username,
                });
            }
        }
        None
    }

    fn can_link_member(&self, uuid: PlayerUuid) -> bool {
        self.sure_membership(uuid) == Membership::In && self.can_auto_link(uuid)
    }

    // Link members searches too, and nobody here waits for its answers.
    pub(super) fn join_search_answered(
        &mut self,
        username: &str,
        search: &MemberSearch,
    ) -> Vec<Action> {
        let searches = &mut self.join_links.searches;
        let awaited = (searches.current)
            .take_if(|searched| searched == username)
            .is_some();
        let counts = awaited && !searches.ended;
        searches.ended &= !awaited;
        match search {
            MemberSearch::Member(member) if counts => self.account_found(member.discord, username),
            _ => vec![],
        }
    }

    // The bridge's server has this account. Two players with its name are a conflict, which staff
    // settle.
    pub(super) fn account_found(&mut self, member: NonZeroU64, username: &str) -> Vec<Action> {
        let named = |name: &JoinLink| name.username.eq_ignore_ascii_case(username);
        let players: Vec<PlayerUuid> = (self.join_links.names.iter())
            .filter(|name| named(name))
            .map(|name| name.uuid)
            .collect();
        let unsure = |uuid: &PlayerUuid| self.sure_membership(*uuid) == Membership::Unknown;
        match players[..] {
            [] => vec![],
            _ if self.links.of_discord(member).is_some() => {
                Vec::from_iter(self.join_links.forget_names(named))
            }
            // One of them can have left the guild.
            _ if !self.join_links.listed || players.iter().any(unsure) => vec![],
            [uuid] if self.can_link_member(uuid) => self.auto_link(Link {
                discord: member,
                uuid,
            }),
            [_] => vec![],
            _ => Vec::from_iter(self.join_links.forget_names(named)),
        }
    }

    // The notice is saved first, so a crash before the save of the link leaves no link that its
    // member never hears about.
    fn auto_link(&mut self, link: Link) -> Vec<Action> {
        let mut actions = vec![self.link_notices.add(link.clone())];
        let player = self.link_name(&link);
        let text = format!(
            "<@{}> is linked to {player}, because {player}'s Hypixel profile names their Discord account.",
            link.discord
        );
        let head = CardHead::Thumbnail(link.uuid);
        let uuid = link.uuid;
        actions.extend(self.make_link(link).0);
        let entry = Card::entry(GREEN, Some(head), "Auto-link", &text, &[], uuid.as_str());
        actions.push(Action::audit(entry));
        actions
    }
}
