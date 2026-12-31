use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::{Duration, Instant};

use super::link_members_page::LinkMembersView;
use super::link_suggestions::{ServerMember, tagless};
use super::{Action, Core, MemberSearch, NameSearch, PlayerUuid};

// A member can join the server at any time, and no answer tells of it later, so Link members
// searches for a name again after this long.
const FRESH: Duration = Duration::from_secs(3600);

// Each search during an outage would fail, so after a failure all of them wait this long.
const FAILED_PAUSE: Duration = Duration::from_secs(300);

// The searches of Link members, one at a time, while it has no list of the server members. A bot
// without the Server Members intent searches for the accounts that the unlinked players' Hypixel
// profiles name. On a large server, it searches for each name of the unlinked players.
#[derive(Default)]
pub struct MemberSearches {
    // By Discord username, with the time of the answer. None is no such member.
    answered: HashMap<String, (Instant, Option<ServerMember>)>,
    // The answers of a large server, the newest last.
    found: Vec<Found>,
    current: Option<Search>,
    // The last search failed, and none started since.
    failed_at: Option<Instant>,
}

struct Found {
    name: String,
    at: Instant,
    members: Vec<ServerMember>,
}

#[derive(Clone, PartialEq)]
enum Search {
    // For the one member with exactly this username.
    Account(String),
    // For the members whose username or nickname starts with this name.
    Name(String),
}

// How far the searches for a player's names on a large server are.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum NamesSearched {
    All,
    Waiting,
    Failed,
}

// What the search for the account that a player's profile names says.
#[derive(Clone, PartialEq)]
pub(super) enum Searched {
    Found(ServerMember),
    // No such member, or a profile that names no possible username.
    Nobody,
    Waiting,
    Failed,
}

// Discord usernames are 2 to 32 of these characters. A profile can hold anything, such as an
// old name with #1234, which no member has now.
pub(super) fn discord_username(named: &str) -> Option<String> {
    let name = named.trim().to_ascii_lowercase();
    let valid = (2..=32).contains(&name.len())
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'.');
    valid.then_some(name)
}

// The username to search for. An old tag is no part of it.
fn searched_name(named: &str) -> Option<String> {
    discord_username(&tagless(named))
}

impl MemberSearches {
    pub(super) fn searched(&self, named: Option<&str>) -> Searched {
        let Some(username) = named.and_then(searched_name) else {
            return Searched::Nobody;
        };
        match self.answered.get(&username) {
            Some((_, Some(member))) => Searched::Found(member.clone()),
            Some((_, None)) => Searched::Nobody,
            None if self.failed_at.is_some() => Searched::Failed,
            None => Searched::Waiting,
        }
    }

    fn found(&self, name: &str) -> Option<&Found> {
        self.found.iter().find(|found| found.name == name)
    }

    // Each member whom an answer found, once, by Discord ID. Several searches can find the same
    // member, and the newest answer has the current names.
    pub(super) fn found_members(&self) -> Vec<ServerMember> {
        let members: BTreeMap<_, _> = (self.found.iter())
            .flat_map(|found| &found.members)
            .map(|member| (member.discord, member))
            .collect();
        members.into_values().cloned().collect()
    }
}

impl Core {
    // The distinct names that a large server is searched for, with the ones on the Hypixel
    // profiles first, because staff wait for the player whom they picked. A player without a known
    // name shows as a UUID, which is no name to search for.
    fn searched_names(&self, players: &[PlayerUuid]) -> Vec<String> {
        let on_profiles = players
            .iter()
            .filter_map(|uuid| self.profile_names.named(uuid));
        let in_game = players.iter().filter_map(|uuid| self.name_of(*uuid));
        let mut seen = HashSet::new();
        (on_profiles.chain(in_game).filter_map(searched_name))
            .filter(|name| seen.insert(name.clone()))
            .collect()
    }

    pub(super) fn names_searched(&self, player: PlayerUuid) -> NamesSearched {
        let searches = &self.member_searches;
        let names = self.searched_names(&[player]);
        if names.iter().all(|name| searches.found(name).is_some()) {
            NamesSearched::All
        } else if searches.failed_at.is_some() {
            NamesSearched::Failed
        } else {
            NamesSearched::Waiting
        }
    }

    // How many searches of the page have an answer, while some still wait for one.
    pub(super) fn search_progress(&self, view: &LinkMembersView) -> Option<(usize, usize)> {
        let searches = &self.member_searches;
        let unlinked = self.unlinked_members();
        let (done, all) = if view.lacks_intent() {
            let named = unlinked
                .iter()
                .filter_map(|uuid| self.profile_names.named(uuid));
            let names: Vec<String> = named.filter_map(searched_name).collect();
            let done = names
                .iter()
                .filter(|name| searches.answered.contains_key(*name));
            (done.count(), names.len())
        } else if view.on_large_server() {
            let names = self.searched_names(&unlinked);
            let done = names.iter().filter(|name| searches.found(name).is_some());
            (done.count(), names.len())
        } else {
            return None;
        };
        (done < all && searches.failed_at.is_none()).then_some((done, all))
    }

    // Only the answers for these players stay.
    pub(super) fn keep_searches(&mut self, players: &[PlayerUuid]) {
        let names = self.searched_names(players);
        let searches = &mut self.member_searches;
        (searches.answered).retain(|username, _| names.contains(username));
        searches.found.retain(|found| names.contains(&found.name));
        self.found_members_changed();
    }

    fn found_members_changed(&mut self) {
        for view in self.panels.views_mut::<LinkMembersView>() {
            view.suggested.clear();
        }
    }

    // Starts the next search that an open page still needs, unless one runs.
    pub(super) fn next_member_search(&mut self, now: Instant) -> Vec<Action> {
        let searches = &self.member_searches;
        let paused = (searches.failed_at).is_some_and(|at| now.duration_since(at) < FAILED_PAUSE);
        if searches.current.is_some() || paused || self.server_left() {
            return vec![];
        }
        let Some(search) = self.wanted_search(now) else {
            return vec![];
        };
        self.member_searches.failed_at = None;
        self.member_searches.current = Some(search.clone());
        vec![match search {
            Search::Account(username) => Action::FindMember {
                server: None,
                username,
            },
            Search::Name(name) => Action::SearchMembers { server: None, name },
        }]
    }

    // A removed link or a new name of a player can need a search, and any event can bring one.
    pub(super) fn name_search_tick(&mut self, now: Instant) -> Vec<Action> {
        if self.needs_search(LinkMembersView::on_large_server) {
            return self.next_member_search(now);
        }
        vec![]
    }

    fn needs_search(&self, page: fn(&LinkMembersView) -> bool) -> bool {
        self.panels.views::<LinkMembersView>().any(page)
    }

    fn wanted_search(&self, now: Instant) -> Option<Search> {
        let searches = &self.member_searches;
        let old = |at: Instant| now.duration_since(at) >= FRESH;
        if self.needs_search(LinkMembersView::lacks_intent) {
            let wanted = (self.unlinked_members().iter())
                .filter_map(|uuid| searched_name(self.profile_names.named(uuid)?))
                .find(|username| (searches.answered.get(username)).is_none_or(|(at, _)| old(*at)));
            if let Some(username) = wanted {
                return Some(Search::Account(username));
            }
        }
        if !self.needs_search(LinkMembersView::on_large_server) {
            return None;
        }
        (self.searched_names(&self.unlinked_members()).into_iter())
            .find(|name| searches.found(name).is_none_or(|found| old(found.at)))
            .map(Search::Name)
    }

    // Whether Link members waits for this answer.
    fn takes_answer(&mut self, search: &Search) -> bool {
        let current = &mut self.member_searches.current;
        let awaited = current.take_if(|current| current == search).is_some();
        awaited && !self.server_left()
    }

    // After a move away and back, an answer from before the move can come, and nobody waits for it.
    // An answer from before the bot's return to the server says nothing about the members after it.
    pub(super) fn member_found(
        &mut self,
        username: &str,
        search: MemberSearch,
        now: Instant,
    ) -> Vec<Action> {
        if !self.takes_answer(&Search::Account(username.into())) {
            return vec![];
        }
        let member = match search {
            MemberSearch::Member(member) => Some(member),
            MemberSearch::NoMember => None,
            MemberSearch::Failed => {
                self.member_searches.failed_at = Some(now);
                return vec![];
            }
        };
        (self.member_searches.answered).insert(username.into(), (now, member));
        self.next_member_search(now)
    }

    pub(super) fn members_searched(
        &mut self,
        name: String,
        search: NameSearch,
        now: Instant,
    ) -> Vec<Action> {
        if !self.takes_answer(&Search::Name(name.clone())) {
            return vec![];
        }
        let NameSearch::Members(members) = search else {
            self.member_searches.failed_at = Some(now);
            return vec![];
        };
        let found = &mut self.member_searches.found;
        found.retain(|found| found.name != name);
        found.push(Found {
            name,
            at: now,
            members,
        });
        self.found_members_changed();
        self.next_member_search(now)
    }
}
