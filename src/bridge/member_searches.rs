use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use super::auto_link::discord_username;
use super::link_members_page::LinkMembersView;
use super::link_suggestions::{ServerMember, tagless};
use super::{Action, Core, MemberSearch};

// A member can join the server at any time, and without the Server Members intent Discord does
// not tell the bot, so Link members searches for a username again after this long.
const FRESH: Duration = Duration::from_secs(3600);

// Each search during an outage would fail, so after a failure all of them wait this long.
const FAILED_PAUSE: Duration = Duration::from_secs(300);

// The server members whom the unlinked players' Hypixel profiles name, which Link members
// searches for one at a time while the bot lacks the Server Members intent.
#[derive(Default)]
pub struct MemberSearches {
    // By Discord username, with the time of the answer. None is no such member.
    answered: HashMap<String, (Instant, Option<ServerMember>)>,
    current: Option<String>,
    // The last search failed, and none started since.
    failed_at: Option<Instant>,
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

// The username to search for. An old tag is no part of it.
fn searched_name(named: &str) -> Option<String> {
    discord_username(&tagless(named))
}

impl MemberSearches {
    pub(super) fn searching(&self, username: &str) -> bool {
        self.current.as_deref() == Some(username)
    }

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

    // How many of these profile names have an answer, while some still wait for one.
    pub(super) fn progress<'a>(
        &self,
        named: impl Iterator<Item = &'a str>,
    ) -> Option<(usize, usize)> {
        let names: Vec<String> = named.filter_map(searched_name).collect();
        let done = (names.iter())
            .filter(|name| self.answered.contains_key(*name))
            .count();
        (done < names.len() && self.failed_at.is_none()).then_some((done, names.len()))
    }

    pub(super) fn keep<'a>(&mut self, named: impl Iterator<Item = &'a str>) {
        let names: HashSet<String> = named.filter_map(searched_name).collect();
        self.answered.retain(|username, _| names.contains(username));
    }
}

impl Core {
    // Starts the next search that an open page still needs, unless one runs.
    pub(super) fn next_member_search(&mut self, now: Instant) -> Vec<Action> {
        let searches = &self.member_searches;
        let paused = (searches.failed_at).is_some_and(|at| now.duration_since(at) < FAILED_PAUSE);
        let mut views = self.panels.views::<LinkMembersView>();
        if searches.current.is_some()
            || paused
            || self.server_left()
            || !views.any(LinkMembersView::lacks_intent)
        {
            return vec![];
        }
        let next = (self.unlinked_members().iter())
            .filter_map(|uuid| searched_name(self.profile_names.named(uuid)?))
            .find(|username| {
                let fresh = (searches.answered.get(username))
                    .is_some_and(|(at, _)| now.duration_since(*at) < FRESH);
                !fresh && !self.auto_links.searching(username)
            });
        let Some(username) = next else {
            return vec![];
        };
        self.member_searches.failed_at = None;
        self.member_searches.current = Some(username.clone());
        vec![Action::FindMember {
            server: None,
            username,
        }]
    }

    // Each answer counts, also one that auto-link asked for.
    pub(super) fn member_searched(
        &mut self,
        username: &str,
        search: &MemberSearch,
        now: Instant,
    ) -> Vec<Action> {
        let own = self.member_searches.searching(username);
        // After a move to another server, a late answer is about the members of the old one.
        if !own && !self.auto_links.searching(username) {
            return vec![];
        }
        if own {
            self.member_searches.current = None;
        }
        // As in auto-link, an answer from before the removal says nothing about the members after
        // the return.
        if self.server_left() {
            return vec![];
        }
        let member = match search {
            MemberSearch::Member(member) => Some(member.clone()),
            MemberSearch::NoMember => None,
            MemberSearch::Failed => {
                self.member_searches.failed_at = Some(now);
                return vec![];
            }
        };
        (self.member_searches.answered).insert(username.into(), (now, member));
        self.next_member_search(now)
    }
}
