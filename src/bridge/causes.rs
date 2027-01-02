use std::num::NonZeroU64;

use super::commands::Definition;
use super::fetches::Source;
use super::requester::Caller;
use super::{Action, Core, HypixelKey, NamedPlayer};

// What asked for a request to the Hypixel API, for the log line about it. Hypixel's API policy
// allows a read only when a person asks for something that needs it. So each cause holds that
// person, except the sync of the roles, which the policy allows, the key check at the start, and a
// missing cause.
#[derive(Debug, Clone, PartialEq)]
pub enum Cause {
    Command(&'static str, Person),
    TopWeek(Person),
    Waitlist(NonZeroU64),
    // A press on Join of a competition, which looks for the member's own player.
    CompetitionJoin(NonZeroU64),
    // The level check of the player who wants to join.
    JoinRequest(NamedPlayer),
    GuildJoin(NamedPlayer),
    MemberCard(NonZeroU64),
    LinkMembers(NonZeroU64),
    Purge(NonZeroU64),
    AutomaticRanks(NonZeroU64),
    RankRoles(NonZeroU64),
    CommandPermissions(NonZeroU64),
    RoleSync,
    KeyCheckAtStart,
    // Staff opened the panel.
    KeyCheck(NonZeroU64),
    // A request that went around ask_hypixel. Its line shows the mistake.
    Missing(NoCause),
}

// Only this module makes one, so no feature can give it as a cause.
#[derive(Debug, Clone, PartialEq)]
pub struct NoCause(());

#[derive(Debug, Clone, PartialEq)]
pub enum Person {
    Discord(NonZeroU64),
    Game(NamedPlayer),
}

impl From<&Caller> for Person {
    fn from(caller: &Caller) -> Self {
        match caller {
            Caller::Game(player) => Person::Game(player.into()),
            Caller::Discord(member) => Person::Discord(*member),
        }
    }
}

impl Cause {
    // The main name of the command, also after an alias.
    pub(super) fn command(definition: &Definition, caller: &Caller) -> Self {
        Cause::Command(definition.name, caller.into())
    }

    pub fn name(&self) -> &'static str {
        match self {
            Cause::Command(name, _) => name,
            Cause::TopWeek(_) => "top week",
            Cause::Waitlist(_) => "waitlist",
            Cause::CompetitionJoin(_) => "competition join",
            Cause::JoinRequest(_) => "join request",
            Cause::GuildJoin(_) => "guild join",
            Cause::MemberCard(_) => "member card",
            Cause::LinkMembers(_) => "link members",
            Cause::Purge(_) => "purge",
            Cause::AutomaticRanks(_) => "automatic ranks",
            Cause::RankRoles(_) => "rank roles",
            Cause::CommandPermissions(_) => "command permissions",
            Cause::RoleSync => "role sync",
            Cause::KeyCheckAtStart | Cause::KeyCheck(_) => "key check",
            Cause::Missing(_) => "missing",
        }
    }

    // Whether a person waits for an answer. A panel reads too, but its page shows without the data,
    // and a player who joins hears nothing of the read.
    pub(super) fn answers_a_person(&self) -> bool {
        match self {
            Cause::Command(..)
            | Cause::TopWeek(_)
            | Cause::Waitlist(_)
            | Cause::CompetitionJoin(_) => true,
            Cause::JoinRequest(_)
            | Cause::GuildJoin(_)
            | Cause::MemberCard(_)
            | Cause::LinkMembers(_)
            | Cause::Purge(_)
            | Cause::AutomaticRanks(_)
            | Cause::RankRoles(_)
            | Cause::CommandPermissions(_)
            | Cause::RoleSync
            | Cause::KeyCheckAtStart
            | Cause::KeyCheck(_)
            | Cause::Missing(_) => false,
        }
    }

    // None when no person asked.
    pub fn asked_by(&self) -> Option<Person> {
        match self {
            Cause::Command(_, person) | Cause::TopWeek(person) => Some(person.clone()),
            Cause::JoinRequest(player) | Cause::GuildJoin(player) => {
                Some(Person::Game(player.clone()))
            }
            Cause::Waitlist(member)
            | Cause::CompetitionJoin(member)
            | Cause::MemberCard(member)
            | Cause::LinkMembers(member)
            | Cause::Purge(member)
            | Cause::AutomaticRanks(member)
            | Cause::RankRoles(member)
            | Cause::CommandPermissions(member)
            | Cause::KeyCheck(member) => Some(Person::Discord(*member)),
            Cause::RoleSync | Cause::KeyCheckAtStart | Cause::Missing(_) => None,
        }
    }
}

// A request that carries a Hypixel key, for its log line. It holds the kind of the fetch and not the
// fetch, because Hypixel's API policy forbids to keep who looked up whom.
#[derive(Debug, Clone, PartialEq)]
pub struct KeyRequest {
    pub kind: &'static str,
    pub key: HypixelKey,
    pub cause: Cause,
}

impl Core {
    // The line goes ahead of its request, one for each try.
    pub(super) fn log_key_requests(&self, actions: Vec<Action>) -> Vec<Action> {
        (actions.into_iter())
            .flat_map(|action| {
                let request = self.key_request(&action).map(Action::LogKeyRequest);
                request.into_iter().chain([action])
            })
            .collect()
    }

    fn key_request(&self, action: &Action) -> Option<KeyRequest> {
        let (fetch, key) = match action {
            Action::Fetch(fetch) if fetch.source() == Source::Hypixel => {
                (fetch, HypixelKey::Application)
            }
            Action::FetchWithGuildKey(fetch) => (fetch, HypixelKey::Guild),
            _ => return None,
        };
        let cause = (self.lookups.cause_of(fetch).cloned()).unwrap_or(Cause::Missing(NoCause(())));
        Some(KeyRequest {
            kind: fetch.name(),
            key,
            cause,
        })
    }
}
