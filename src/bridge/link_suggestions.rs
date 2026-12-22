use std::cell::{Ref, RefCell};
use std::collections::{HashMap, HashSet, VecDeque};
use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::link_members_page::LinkMembersView;
use super::lookups::{KeyState, Question};
use super::{Action, Core, PlayerUuid};

// Link members reads a profile again once its last read is this old.
const FRESH: Duration = Duration::from_secs(3600);

#[derive(Debug, Clone, PartialEq)]
pub enum ServerMemberRead {
    // Every member of the Discord server but the bots.
    Members(Vec<ServerMember>),
    // The bot lacks the Server Members intent, so Discord was not asked for the members.
    NoIntent,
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

// The server members suggested for one unlinked guild member.
pub(super) struct Suggestion {
    pub uuid: PlayerUuid,
    pub candidates: Vec<Candidate>,
    // The other players who share a candidate with this one.
    pub shared: Vec<PlayerUuid>,
}

// What the suggestions depend on beside the server members: each unlinked member with the
// Minecraft name and the profile's Discord name without a tag, both in lowercase, and the
// linked Discord members.
#[derive(PartialEq)]
struct Inputs {
    players: Vec<(PlayerUuid, String, Option<String>)>,
    linked: Vec<NonZeroU64>,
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
            [only] if self.shared.is_empty() && only.source == Source::Profile => {
                Some(only.member.discord)
            }
            _ => None,
        }
    }
}

// The Discord names on the guild members' Hypixel profiles, which auto-link and /link read
// too.
#[derive(Default)]
pub struct ProfileNames {
    // By UUID, with the time of the read.
    read: HashMap<PlayerUuid, (Instant, Option<String>)>,
    // One read at a time, as auto-link does, so the page never floods the API or holds up
    // lookups.
    queue: VecDeque<PlayerUuid>,
    current: Option<PlayerUuid>,
}

// A profile can hold an old Discord name with its #1234 tag.
fn tagless(named: &str) -> String {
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
        let inputs = Inputs {
            players: (self.unlinked_members().into_iter())
                .map(|uuid| {
                    let player = self.shown_name(&uuid).plain().to_lowercase();
                    let named = self.profile_names.read.get(&uuid);
                    let named = named.and_then(|(_, named)| named.as_deref()).map(tagless);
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
            let suggestions = worked_out(&inputs, view.server());
            *cache.borrow_mut() = Some((inputs, suggestions));
        }
        Ref::map(cache.borrow(), |cached| {
            cached
                .as_ref()
                .map_or(&[][..], |(_, suggestions)| suggestions)
        })
    }

    // Reads the profiles of these players that no read in the last hour covers.
    pub(super) fn read_profile_names(
        &mut self,
        players: Vec<PlayerUuid>,
        now: Instant,
    ) -> Vec<Action> {
        if !self.settings.lookups() {
            return vec![];
        }
        let names = &mut self.profile_names;
        for uuid in players {
            let fresh = (names.read.get(&uuid)).is_some_and(|(at, _)| now - *at < FRESH);
            if !fresh && !names.queue.contains(&uuid) && names.current != Some(uuid) {
                names.queue.push_back(uuid);
            }
        }
        if self.profile_names.current.is_some() {
            return vec![];
        }
        self.profile_name_next(now)
    }

    // A full list shows every member, so the reads of players who left or got a link go. While a
    // Link members page is open, the reads of the unlinked members start.
    pub(super) fn link_members_listed(&mut self, now: Instant) -> Vec<Action> {
        let unlinked = self.unlinked_members();
        (self.profile_names.read).retain(|uuid, _| unlinked.contains(uuid));
        self.read_while_open(unlinked, now)
    }

    // A member whose UUID became known, such as a pending name that the directory named.
    pub(super) fn link_members_named(&mut self, uuid: PlayerUuid, now: Instant) -> Vec<Action> {
        if !self.unlinked_members().contains(&uuid) {
            return vec![];
        }
        self.read_while_open(vec![uuid], now)
    }

    fn read_while_open(&mut self, players: Vec<PlayerUuid>, now: Instant) -> Vec<Action> {
        if self.panels.views::<LinkMembersView>().next().is_none() {
            return vec![];
        }
        self.read_profile_names(players, now)
    }

    fn profile_name_next(&mut self, now: Instant) -> Vec<Action> {
        self.profile_names.current = self.profile_names.queue.pop_front();
        match self.profile_names.current {
            Some(uuid) => self.ask_hypixel(Question::DiscordName(uuid), now),
            None => vec![],
        }
    }

    // Each answer counts, also one that auto-link or /link asked for.
    pub(super) fn profile_name_read(
        &mut self,
        uuid: PlayerUuid,
        named: &Result<Option<String>, String>,
        now: Instant,
    ) -> Vec<Action> {
        if let Ok(named) = named {
            (self.profile_names.read).insert(uuid, (now, named.clone()));
        }
        if self.profile_names.current != Some(uuid) {
            return vec![];
        }
        // With a refused key, each read would fail at Hypixel.
        if named.is_err() && self.lookups.key == KeyState::Rejected {
            self.profile_names.queue.clear();
        }
        self.profile_name_next(now)
    }

    // How many of the unlinked members' profiles are read, while reads are running.
    pub(super) fn profile_reads(&self, unlinked: &[PlayerUuid]) -> Option<usize> {
        self.profile_names.current.map(|_| {
            (unlinked.iter())
                .filter(|uuid| self.profile_names.read.contains_key(uuid))
                .count()
        })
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
    let mut suggestions: Vec<Suggestion> = (inputs.players.iter())
        .map(|(uuid, player, named)| {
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
