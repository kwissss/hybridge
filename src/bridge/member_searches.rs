use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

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

// Discord usernames are 2 to 32 of these characters. A profile can hold anything, such as an
// old name with #1234, which no member has now.
fn discord_username(named: &str) -> Option<String> {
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
        let needed = (self.panels.views::<LinkMembersView>()).any(LinkMembersView::lacks_intent);
        if searches.current.is_some() || paused || self.server_left() || !needed {
            return vec![];
        }
        let wanted: Vec<String> = (self.unlinked_members().iter())
            .filter_map(|uuid| searched_name(self.profile_names.named(uuid)?))
            .filter(|username| {
                (searches.answered.get(username))
                    .is_none_or(|(at, _)| now.duration_since(*at) >= FRESH)
            })
            .collect();
        // The answer to a search that is on its way already comes here too, so the next name goes.
        for username in wanted {
            if let Some(find) = self.find_member(&username) {
                self.member_searches.failed_at = None;
                self.member_searches.current = Some(username);
                return vec![find];
            }
        }
        vec![]
    }

    pub(super) fn link_members_found(
        &mut self,
        username: &str,
        search: Option<&MemberSearch>,
        now: Instant,
    ) -> Vec<Action> {
        (self.member_searches.current).take_if(|searched| searched == username);
        let member = match search {
            Some(MemberSearch::Member(member)) => Some(member.clone()),
            Some(MemberSearch::NoMember) => None,
            Some(MemberSearch::Failed) => {
                self.member_searches.failed_at = Some(now);
                return vec![];
            }
            None => return vec![],
        };
        (self.member_searches.answered).insert(username.into(), (now, member));
        self.next_member_search(now)
    }
}
