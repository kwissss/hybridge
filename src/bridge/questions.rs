use std::time::{Duration, Instant};

use serde_json::Value;

use super::fetches::{Fetch, unavailable};
use super::guild_api::{NamedGuild, PlayerGuild, guild_of, named_guild_of, player_guild_of};
use super::guild_data::GuildRead;
use super::lookups::{GUILD_TTL, PLAYER_TTL};
use super::online_status::{LastLogout, Session};
use super::player_api::{
    Achievements, ActiveProfiles, Garden, Profiles, achievements_of, discord_name_of, garden_of,
    museums_of, profiles_of,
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
}

// What the API said about a player.
#[derive(Clone)]
pub(super) struct Read<T> {
    pub found: T,
    // When the API gave it, also for an answer from the cache.
    pub at: Instant,
}

// The Hypixel API's answer to a question, Err when it did not answer.
pub(super) enum Answer {
    // None when the player has no SkyBlock profile.
    Profile(PlayerUuid, Result<Read<Option<ActiveProfiles>>, String>),
    // None when the Hypixel profile names no Discord account.
    DiscordName(PlayerUuid, Result<Read<Option<String>>, String>),
    Guild(Result<GuildRead, String>),
    // None when the player is in no guild.
    GuildOf(PlayerUuid, Result<Option<PlayerGuild>, String>),
    // None when no guild has the name.
    GuildByName(String, Result<Option<NamedGuild>, String>),
    Session(PlayerUuid, Result<Session, String>),
    LastLogout(PlayerUuid, Result<LastLogout, String>),
    Achievements(PlayerUuid, Result<Read<Achievements>, String>),
    // None when the player hides the museum or never used it, which Hypixel does not tell apart.
    Museum(PlayerUuid, ProfileId, Result<Read<Option<Value>>, String>),
    // None when the profile has no Garden.
    Garden(PlayerUuid, ProfileId, Result<Read<Option<Garden>>, String>),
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
        }
    }

    pub fn failed(self, text: String) -> Answer {
        match self {
            Question::Profile(uuid) => Answer::Profile(uuid, Err(text)),
            Question::DiscordName(uuid) => Answer::DiscordName(uuid, Err(text)),
            Question::Guild(_) => Answer::Guild(Err(text)),
            Question::GuildOf(uuid) => Answer::GuildOf(uuid, Err(text)),
            Question::GuildByName(name) => Answer::GuildByName(name, Err(text)),
            Question::Session(uuid) => Answer::Session(uuid, Err(text)),
            Question::LastLogout(uuid) => Answer::LastLogout(uuid, Err(text)),
            Question::Achievements(uuid) => Answer::Achievements(uuid, Err(text)),
            Question::Museum(uuid, profile) => Answer::Museum(uuid, profile, Err(text)),
            Question::Garden(uuid, profile) => Answer::Garden(uuid, profile, Err(text)),
        }
    }

    // The API gave the body at this time.
    pub fn answer(self, body: &str, at: Instant) -> Answer {
        let text = unavailable(&self.fetch());
        match self {
            Question::Profile(uuid) => {
                let found = match profiles_of(body, uuid) {
                    Profiles::NotAList => Err(text),
                    Profiles::NoProfile => Ok(None),
                    Profiles::Found(profile) => Ok(Some(*profile)),
                };
                Answer::Profile(uuid, found.map(|found| Read { found, at }))
            }
            Question::DiscordName(uuid) => Answer::DiscordName(
                uuid,
                discord_name_of(body)
                    .map(|found| Read { found, at })
                    .map_err(|()| text),
            ),
            Question::Guild(_) => Answer::Guild(
                guild_of(body)
                    .map(|guild| GuildRead { guild, at })
                    .map_err(|()| text),
            ),
            Question::GuildOf(uuid) => {
                Answer::GuildOf(uuid, player_guild_of(body, uuid).map_err(|()| text))
            }
            Question::GuildByName(name) => {
                Answer::GuildByName(name, named_guild_of(body).map_err(|()| text))
            }
            Question::Session(uuid) => Answer::Session(uuid, Session::read(body).ok_or(text)),
            Question::LastLogout(uuid) => {
                Answer::LastLogout(uuid, LastLogout::read(body).ok_or(text))
            }
            Question::Achievements(uuid) => {
                let found = achievements_of(body).map(|found| Read { found, at });
                Answer::Achievements(uuid, found.map_err(|()| text))
            }
            Question::Museum(uuid, profile) => Answer::Museum(
                uuid,
                profile,
                museums_of(body)
                    .map(|mut museums| Read {
                        found: museums.remove(uuid.as_str()),
                        at,
                    })
                    .ok_or(text),
            ),
            Question::Garden(uuid, profile) => {
                let found = garden_of(body).map(|found| Read { found, at });
                Answer::Garden(uuid, profile, found.map_err(|()| text))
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
