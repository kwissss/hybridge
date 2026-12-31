use std::cell::{Ref, RefCell};
use std::collections::{HashMap, HashSet};
use std::num::NonZeroU64;
use std::time::Instant;

use super::asking::Asking;
use super::link_members_page::{LinkMembersView, Shows};
use super::lookups::PLAYER_TTL;
use super::member_searches::{NamesSearched, Searched};
use super::questions::{Question, Read};
use super::{Action, Cause, Core, PlayerUuid};

#[derive(Debug, Clone, PartialEq)]
pub enum ServerMemberRead {
    // Every member of the Discord server but the bots.
    Members(Vec<ServerMember>),
    // The bot lacks the Server Members intent, so Discord was not asked for the members.
    NoIntent,
    // The server has too many members to read them all, so Discord was not asked for them.
    Large,
    // Discord did not answer, so the read says nothing about the members.
    Failed,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ServerMember {
    pub discord: NonZeroU64,
    pub username: String,
    // The account's display name and the nickname on the server, where they are set.
    pub display_name: Option<String>,
    pub nickname: Option<String>,
    pub avatar: String,
}

impl ServerMember {
    // The name that the server shows.
    pub(super) fn shown(&self) -> &str {
        (self.nickname.as_deref())
            .or(self.display_name.as_deref())
            .unwrap_or(&self.username)
    }
}

// Why a server member is suggested for a player, strongest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Source {
    // The player's Hypixel profile names the member's username, which is proof.
    Profile,
    // The profile names the member's display name or nickname, as after a change of username.
    ProfileName,
    // A name of the member matches the Minecraft name.
    Name,
}

pub(super) struct Candidate {
    pub member: ServerMember,
    pub source: Source,
}

// The server members suggested for one unlinked guild member. Several candidates, or a candidate
// that another player shares, are a conflict.
pub(super) struct Suggestion {
    pub uuid: PlayerUuid,
    pub candidates: Vec<Candidate>,
    // The other players who share a candidate with this one.
    pub shared: Vec<PlayerUuid>,
    // Discord did not answer a search for this player.
    pub search_failed: bool,
    // No search for this player waits for an answer, which could bring another candidate.
    pub all_searched: bool,
}

// What the suggestions depend on beside the server members: each unlinked member with the
// Minecraft name and the profile's Discord name without a tag, both in lowercase, and the
// linked Discord members. Without a list of the server members, also the searches.
#[derive(PartialEq)]
struct Inputs {
    players: Vec<(PlayerUuid, String, Option<String>)>,
    linked: Vec<NonZeroU64>,
    searches: Option<Searches>,
}

// In the order of the players.
#[derive(PartialEq)]
enum Searches {
    // Without the Server Members intent, the accounts that the profiles name stand in for the
    // server members.
    Accounts(Vec<Searched>),
    // On a large server, the members whom the searches found do.
    Names(Vec<NamesSearched>),
}

// The suggestions of one Link members view, which a server can make costly to work out, so a
// draw works them out again only after their inputs changed.
#[derive(Default)]
pub(super) struct Suggested(RefCell<Option<(Inputs, Vec<Suggestion>)>>);

impl Suggested {
    // The server members changed.
    pub(super) fn clear(&mut self) {
        *self.0.get_mut() = None;
    }
}

impl Suggestion {
    // The member whom the player's Hypixel profile names, with no conflict.
    pub(super) fn proof(&self) -> Option<NonZeroU64> {
        match self.candidates.as_slice() {
            [only]
                if self.shared.is_empty()
                    && only.source == Source::Profile
                    && self.all_searched =>
            {
                Some(only.member.discord)
            }
            _ => None,
        }
    }
}

// The Discord names on the guild members' Hypixel profiles, which /link reads too.
#[derive(Default)]
pub struct ProfileNames {
    // By UUID, with the time of the read.
    read: HashMap<PlayerUuid, (Instant, Option<String>)>,
    // The players whom staff picked on Link members, until the answer.
    picked: Asking<()>,
}

impl ProfileNames {
    pub(super) fn named(&self, uuid: &PlayerUuid) -> Option<&str> {
        self.read.get(uuid)?.1.as_deref()
    }

    pub(super) fn reading(&self, uuid: PlayerUuid) -> bool {
        self.picked.has(uuid)
    }

    // The player can have another Discord account by now.
    pub(super) fn forget_old(&mut self, now: Instant) {
        self.read.retain(|_, (at, _)| now - *at < PLAYER_TTL);
    }
}

// A profile can hold an old Discord name with its #1234 tag.
pub(super) fn tagless(named: &str) -> String {
    let named = named.trim();
    let tagless = match named.rsplit_once('#') {
        Some((name, tag)) if tag.len() == 4 && tag.bytes().all(|b| b.is_ascii_digit()) => name,
        _ => named,
    };
    tagless.to_lowercase()
}

fn squashed(name: &str) -> String {
    name.chars()
        .filter(|c| !matches!(c, '_' | '.' | '-' | ' '))
        .flat_map(char::to_lowercase)
        .collect()
}

fn word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

// The name with no letter, digit, or underscore right before or after it, as in
// "Sir Mossy (EU)". Both are in lowercase.
fn whole_word(name: &str, text: &str) -> bool {
    text.match_indices(name).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + name.len()..].chars().next();
        !before.is_some_and(word_char) && !after.is_some_and(word_char)
    })
}

// A server member's names in the forms that the rules compare, made once for all players.
struct MemberNames<'a> {
    member: &'a ServerMember,
    username: String,
    // The display name and the nickname.
    other_names: Vec<String>,
    nickname: Option<String>,
    squashed: Vec<String>,
}

impl<'a> MemberNames<'a> {
    fn new(member: &'a ServerMember) -> Self {
        let names = [&member.nickname, &member.display_name];
        let other_names = names.iter().filter_map(|name| name.as_deref());
        MemberNames {
            member,
            username: member.username.to_lowercase(),
            other_names: other_names.clone().map(str::to_lowercase).collect(),
            nickname: member.nickname.as_deref().map(str::to_lowercase),
            squashed: (other_names.chain([member.username.as_str()]))
                .map(squashed)
                .collect(),
        }
    }

    // The player's squashed Minecraft name, and the profile's Discord name without a tag, both
    // in lowercase.
    fn source(&self, player_squashed: &str, named: Option<&str>) -> Option<Source> {
        if let Some(named) = named.filter(|named| !named.is_empty()) {
            if named == self.username {
                return Some(Source::Profile);
            }
            if self.other_names.iter().any(|name| name == named) {
                return Some(Source::ProfileName);
            }
        }
        let same =
            !player_squashed.is_empty() && self.squashed.iter().any(|name| name == player_squashed);
        same.then_some(Source::Name)
    }

    fn candidate(&self, source: Source) -> Candidate {
        Candidate {
            member: self.member.clone(),
            source,
        }
    }
}

// The one member whose nickname holds the player's name as a whole word. A short name can be a
// word in the nicknames of many strangers, so two such members give no candidate.
fn only_nickname(player: &str, free: &[MemberNames]) -> Option<Candidate> {
    let mut matches = free.iter().filter(|names| {
        (names.nickname.as_deref()).is_some_and(|nickname| whole_word(player, nickname))
    });
    let only = matches.next()?;
    matches
        .next()
        .is_none()
        .then(|| only.candidate(Source::Name))
}

impl Core {
    // The guild members whom the page can link. The bridge account's profile can name an
    // admin, who is not that player.
    pub(super) fn unlinked_members(&self) -> Vec<PlayerUuid> {
        self.members_by_rank()
            .iter()
            .filter_map(|member| member.uuid)
            .filter(|&uuid| self.link_of_uuid(uuid).is_none() && !self.bridge_account.is(uuid))
            .collect()
    }

    // The suggestions for each unlinked guild member, in the order of unlinked_members.
    pub(super) fn link_suggestions<'v>(&self, view: &'v LinkMembersView) -> Ref<'v, [Suggestion]> {
        let unlinked = self.unlinked_members();
        let searches = if view.lacks_intent() {
            let named = unlinked.iter().map(|uuid| self.profile_names.named(uuid));
            let accounts = named.map(|named| self.member_searches.searched(named));
            Some(Searches::Accounts(accounts.collect()))
        } else if view.on_large_server() {
            let names = (unlinked.iter()).map(|uuid| self.names_searched(*uuid));
            Some(Searches::Names(names.collect()))
        } else {
            None
        };
        let inputs = Inputs {
            searches,
            players: (unlinked.into_iter())
                .map(|uuid| {
                    let player = self.shown_name(&uuid).plain().to_lowercase();
                    let named = self.profile_names.named(&uuid).map(tagless);
                    (uuid, player, named)
                })
                .collect(),
            linked: self.links.all().iter().map(|link| link.discord).collect(),
        };
        let cache = &view.suggested.0;
        if cache
            .borrow()
            .as_ref()
            .is_none_or(|(old, _)| *old != inputs)
        {
            let suggestions = match view.on_large_server() {
                true => worked_out(&inputs, &self.member_searches.found_members()),
                false => worked_out(&inputs, view.server()),
            };
            *cache.borrow_mut() = Some((inputs, suggestions));
        }
        Ref::map(cache.borrow(), |cached| {
            cached
                .as_ref()
                .map_or(&[][..], |(_, suggestions)| suggestions)
        })
    }

    // Hypixel's API policy forbids reading a list of players, so only a pick of staff comes here.
    pub(super) fn read_profile_name(
        &mut self,
        uuid: PlayerUuid,
        staff: NonZeroU64,
        now: Instant,
    ) -> Vec<Action> {
        let names = &mut self.profile_names;
        let fresh = (names.read.get(&uuid)).is_some_and(|(at, _)| now - *at < PLAYER_TTL);
        if !self.settings.lookups() || fresh || names.picked.has(uuid) {
            return vec![];
        }
        names.picked.push(uuid, ());
        self.ask_hypixel(Question::DiscordName(uuid), Cause::LinkMembers(staff), now)
    }

    // A full list shows every member, so the reads of players who left or got a link go.
    pub(super) fn link_members_listed(&mut self, now: Instant) -> Vec<Action> {
        let unlinked = self.unlinked_members();
        (self.profile_names.read).retain(|uuid, _| unlinked.contains(uuid));
        self.keep_searches(&unlinked);
        // /link can have read the profile of a new member before.
        self.next_member_search(now)
    }

    // Each answer counts, also one that /link asked for.
    pub(super) fn profile_name_read(
        &mut self,
        uuid: PlayerUuid,
        read: &Result<Read<Option<String>>, String>,
        now: Instant,
    ) -> Vec<Action> {
        if let Ok(Read { found, at }) = read {
            (self.profile_names.read).insert(uuid, (*at, found.clone()));
        }
        let picked = !self.profile_names.picked.collect(uuid).is_empty();
        if picked && read.is_err() {
            for view in self.panels.views_mut::<LinkMembersView>() {
                if let Shows::Review(review) = &mut view.shows {
                    review.read_failed(uuid);
                }
            }
        }
        self.next_member_search(now)
    }
}

// Without the server members, only the account that the profile names can be suggested.
fn searched_suggestion(
    uuid: PlayerUuid,
    searched: &Searched,
    linked: &HashSet<NonZeroU64>,
) -> Suggestion {
    let candidates = match searched {
        Searched::Found(member) if !linked.contains(&member.discord) => vec![Candidate {
            member: member.clone(),
            source: Source::Profile,
        }],
        _ => Vec::new(),
    };
    Suggestion {
        uuid,
        candidates,
        shared: Vec::new(),
        search_failed: *searched == Searched::Failed,
        all_searched: matches!(searched, Searched::Found(_) | Searched::Nobody),
    }
}

// A server member with a link is never suggested.
fn worked_out(inputs: &Inputs, server: &[ServerMember]) -> Vec<Suggestion> {
    let linked: HashSet<NonZeroU64> = inputs.linked.iter().copied().collect();
    let free: Vec<MemberNames> = server
        .iter()
        .filter(|member| !linked.contains(&member.discord))
        .map(MemberNames::new)
        .collect();
    let mut suggestions: Vec<Suggestion> = (inputs.players.iter().enumerate())
        .map(|(at, (uuid, player, named))| {
            let searched = match &inputs.searches {
                Some(Searches::Accounts(accounts)) => {
                    return searched_suggestion(*uuid, &accounts[at], &linked);
                }
                Some(Searches::Names(names)) => names[at],
                None => NamesSearched::All,
            };
            let player_squashed = squashed(player);
            let mut candidates: Vec<Candidate> = free
                .iter()
                .filter_map(|names| {
                    let source = names.source(&player_squashed, named.as_deref())?;
                    Some(names.candidate(source))
                })
                .collect();
            if candidates.is_empty() {
                candidates.extend(only_nickname(player, &free));
            }
            Suggestion {
                uuid: *uuid,
                candidates,
                shared: Vec::new(),
                search_failed: searched == NamesSearched::Failed,
                all_searched: searched == NamesSearched::All,
            }
        })
        .collect();
    let mut by_member: HashMap<NonZeroU64, Vec<PlayerUuid>> = HashMap::new();
    for suggestion in &suggestions {
        for candidate in &suggestion.candidates {
            by_member
                .entry(candidate.member.discord)
                .or_default()
                .push(suggestion.uuid);
        }
    }
    for suggestion in &mut suggestions {
        for candidate in &suggestion.candidates {
            let others = &by_member[&candidate.member.discord];
            for &other in others {
                if other != suggestion.uuid && !suggestion.shared.contains(&other) {
                    suggestion.shared.push(other);
                }
            }
        }
    }
    suggestions
}
