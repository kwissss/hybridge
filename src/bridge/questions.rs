use std::time::{Duration, Instant};

use serde_json::Value;

use super::fetches::Fetch;
use super::guild_api::{NamedGuild, PlayerGuild, guild_of, named_guild_of, player_guild_of};
use super::guild_data::GuildRead;
use super::lookups::{GUILD_TTL, PLAYER_TTL};
use super::online_status::{LastLogout, Session};
use super::player_api::{
    Achievements, ActiveProfiles, BingoEntry, Garden, Profiles, achievements_of, bingo_of,
    discord_name_of, garden_of, museums_of, profiles_of,
};
use super::{PlayerUuid, ProfileId};

// What a feature asks the Hypixel API about a player.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Question {
    // The player's SkyBlock profiles.
    Profile(PlayerUuid),
    // The Discord username that the player's Hypixel profile names.
    DiscordName(PlayerUuid),
    // The guild of the bridge account, with its UUID.
    Guild(PlayerUuid),
    // The guild of any player. The answer changes nothing that the bridge knows of its own guild.
    GuildOf(PlayerUuid),
    // Any guild, by the name that a member typed.
    GuildByName(String),
    // Whether the player is online, and where.
    Session(PlayerUuid),
    LastLogout(PlayerUuid),
    // What Hypixel counts for the player over all profiles.
    Achievements(PlayerUuid),
    // What the player donated to the museum of the SkyBlock profile.
    Museum(PlayerUuid, ProfileId),
    // The Garden of the SkyBlock profile, which a co-op shares.
    Garden(PlayerUuid, ProfileId),
    // What the player did in the Bingo events.
    Bingo(PlayerUuid),
}

// What the API said about a player.
#[derive(Clone)]
pub(super) struct Read<T> {
    pub found: T,
    // When the API gave it, also for an answer from the cache.
    pub at: Instant,
}

// A failed read of a player's data.
pub(super) struct Failed<T> {
    // Why there is no answer.
    pub text: String,
    // The last good answer, while it may stand in for this one. Only a stat command shows it.
    pub old: Option<Read<T>>,
}

pub(super) type PlayerRead<T> = Result<Read<T>, Failed<T>>;

// What the API gave, and when.
pub(super) type Body<'a> = (&'a str, Instant);

// The Hypixel API's answer to a question, Err when it did not answer.
pub(super) enum Answer {
    // None when the player has no SkyBlock profile.
    Profile(PlayerUuid, PlayerRead<Option<ActiveProfiles>>),
    // None when the Hypixel profile names no Discord account.
    DiscordName(PlayerUuid, Result<Read<Option<String>>, String>),
    Guild(Result<GuildRead, String>),
    // None when the player is in no guild.
    GuildOf(PlayerUuid, Result<Option<PlayerGuild>, String>),
    // None when no guild has the name.
    GuildByName(String, Result<Option<NamedGuild>, String>),
    Session(PlayerUuid, Result<Session, String>),
    LastLogout(PlayerUuid, Result<LastLogout, String>),
    Achievements(PlayerUuid, PlayerRead<Achievements>),
    // None when the player hides the museum or never used it, which Hypixel does not tell apart.
    Museum(PlayerUuid, ProfileId, PlayerRead<Option<Value>>),
    // None when the profile has no Garden.
    Garden(PlayerUuid, ProfileId, PlayerRead<Option<Garden>>),
    // Empty for a player who never played Bingo.
    Bingo(PlayerUuid, PlayerRead<Vec<BingoEntry>>),
}

impl Question {
    // Whose data the answer holds. None for a guild that the question names itself.
    pub fn player(&self) -> Option<PlayerUuid> {
        match *self {
            Question::Guild(_) | Question::GuildByName(_) => None,
            Question::Profile(uuid)
            | Question::DiscordName(uuid)
            | Question::Session(uuid)
            | Question::LastLogout(uuid)
            | Question::Achievements(uuid)
            | Question::GuildOf(uuid)
            | Question::Bingo(uuid)
            | Question::Museum(uuid, _)
            | Question::Garden(uuid, _) => Some(uuid),
        }
    }

    pub fn fetch(&self) -> Fetch {
        match *self {
            Question::Profile(uuid) => Fetch::Profiles(uuid),
            Question::DiscordName(uuid)
            | Question::LastLogout(uuid)
            | Question::Achievements(uuid) => Fetch::Player(uuid),
            Question::Guild(uuid) => Fetch::Guild(uuid),
            Question::GuildOf(uuid) => Fetch::GuildOf(uuid),
            Question::GuildByName(ref name) => Fetch::GuildByName(name.clone()),
            Question::Session(uuid) => Fetch::OnlineStatus(uuid),
            Question::Museum(_, profile) => Fetch::Museum(profile),
            Question::Garden(_, profile) => Fetch::Garden(profile),
            Question::Bingo(uuid) => Fetch::Bingo(uuid),
        }
    }

    // The answer in the body, or a failure with the text when there is no body or no data in it.
    pub fn answer(
        self,
        body: Option<Body>,
        old: impl FnOnce() -> Option<(String, Instant)>,
        text: &str,
    ) -> Answer {
        let failed = || text.to_string();
        match self {
            Question::Profile(uuid) => {
                let found = |body: &str| match profiles_of(body, uuid) {
                    Profiles::NotAList => None,
                    Profiles::NoProfile => Some(None),
                    Profiles::Found(profile) => Some(Some(*profile)),
                };
                Answer::Profile(uuid, read_or_old(body, old, text, found))
            }
            Question::DiscordName(uuid) => {
                let found = body.and_then(|body| read(body, |body| discord_name_of(body).ok()));
                Answer::DiscordName(uuid, found.ok_or_else(failed))
            }
            Question::Guild(_) => {
                let guild = body.and_then(|(body, at)| {
                    let guild = guild_of(body).ok()?;
                    Some(GuildRead { guild, at })
                });
                Answer::Guild(guild.ok_or_else(failed))
            }
            Question::GuildOf(uuid) => {
                let guild = body.and_then(|(body, _)| player_guild_of(body, uuid).ok());
                Answer::GuildOf(uuid, guild.ok_or_else(failed))
            }
            Question::GuildByName(name) => {
                let guild = body.and_then(|(body, _)| named_guild_of(body).ok());
                Answer::GuildByName(name, guild.ok_or_else(failed))
            }
            Question::Session(uuid) => {
                let session = body.and_then(|(body, _)| Session::read(body));
                Answer::Session(uuid, session.ok_or_else(failed))
            }
            Question::LastLogout(uuid) => {
                let logout = body.and_then(|(body, _)| LastLogout::read(body));
                Answer::LastLogout(uuid, logout.ok_or_else(failed))
            }
            Question::Achievements(uuid) => {
                let found = |body: &str| achievements_of(body).ok();
                Answer::Achievements(uuid, read_or_old(body, old, text, found))
            }
            Question::Museum(uuid, profile) => {
                let found = |body: &str| Some(museums_of(body)?.remove(uuid.as_str()));
                Answer::Museum(uuid, profile, read_or_old(body, old, text, found))
            }
            Question::Garden(uuid, profile) => {
                let found = |body: &str| garden_of(body).ok();
                Answer::Garden(uuid, profile, read_or_old(body, old, text, found))
            }
            Question::Bingo(uuid) => {
                let found = |body: &str| bingo_of(body).ok();
                Answer::Bingo(uuid, read_or_old(body, old, text, found))
            }
        }
    }

    // Whether a failed read holds back the next one. The features that ask the other questions have
    // rules of their own.
    pub fn pauses(&self) -> bool {
        matches!(
            self,
            Question::Profile(_)
                | Question::Achievements(_)
                | Question::Museum(..)
                | Question::Garden(..)
                | Question::Bingo(_)
        )
    }

    // How long the cache keeps the body. None for one that cannot answer the question.
    pub fn counts_for(&self, body: &str) -> Option<Duration> {
        let (ttl, usable) = match *self {
            Question::Profile(uuid) => (
                PLAYER_TTL,
                !matches!(profiles_of(body, uuid), Profiles::NotAList),
            ),
            Question::DiscordName(_) => (PLAYER_TTL, discord_name_of(body).is_ok()),
            Question::Achievements(_) => (PLAYER_TTL, achievements_of(body).is_ok()),
            Question::Museum(..) => (PLAYER_TTL, museums_of(body).is_some()),
            Question::Garden(..) => (PLAYER_TTL, garden_of(body).is_ok()),
            Question::Bingo(_) => (PLAYER_TTL, bingo_of(body).is_ok()),
            Question::Guild(_) => (GUILD_TTL, guild_of(body).is_ok()),
            // The command keeps its own answer for 15 minutes, and a failed one for 60 seconds.
            Question::Session(_)
            | Question::LastLogout(_)
            | Question::GuildOf(_)
            | Question::GuildByName(_) => return None,
        };
        usable.then_some(ttl)
    }
}

fn read<T>((body, at): Body, found: impl Fn(&str) -> Option<T>) -> Option<Read<T>> {
    let found = found(body)?;
    Some(Read { found, at })
}

fn read_or_old<T>(
    body: Option<Body>,
    old: impl FnOnce() -> Option<(String, Instant)>,
    text: &str,
    found: impl Fn(&str) -> Option<T>,
) -> PlayerRead<T> {
    body.and_then(|body| read(body, &found))
        .ok_or_else(|| Failed {
            text: text.into(),
            old: old().and_then(|(body, at)| read((&body, at), &found)),
        })
}
