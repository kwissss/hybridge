use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use serde_json::Value;

use super::PlayerUuid;
use super::commands::level::skyblock_level;
use super::fetch_queue::{ApiResponse, Fetch, Fetched, unavailable};
use super::guild_api::guild_of;
use super::guild_data::GuildRead;

// Hypixel's API policy asks for caching of hours, and a switch to another profile
// shows after this long.
const PROFILES_TTL: Duration = Duration::from_secs(3600);
// Hypixel's API policy allows guild activity tracking with no more than one request
// for the same player an hour.
const GUILD_TTL: Duration = Duration::from_secs(3600);

// What a feature asks the Hypixel API about a player.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Question {
    // The player's selected SkyBlock profile, and their best level.
    Profile(PlayerUuid),
    // The Discord username that the player's Hypixel profile names.
    DiscordName(PlayerUuid),
    // The player's guild.
    Guild(PlayerUuid),
}

// The Hypixel API's answer to a question, Err when it did not answer.
pub(super) enum Answer {
    // None when the player has no SkyBlock profile.
    Profile(PlayerUuid, Result<Option<Profile>, String>),
    // None when the Hypixel profile names no Discord account.
    DiscordName(PlayerUuid, Result<Option<String>, String>),
    Guild(Result<GuildRead, String>),
}

// A player's data on their selected SkyBlock profile, and their best level.
pub(super) struct Profile {
    // The profile's name, such as Apple.
    pub name: String,
    // The member's object in Hypixel's profile, which each reader takes its fields from.
    pub member: Value,
    // The bank that the profile's members share, or None while the profile hides it.
    pub bank: Option<u64>,
    // The highest SkyBlock level among the player's active profiles, for each check of a level.
    // The selected profile can be a new or a Bingo one.
    pub best_level: u64,
    // The member's object in the profile that has the best level.
    pub best_member: Value,
}

impl Question {
    fn fetch(self) -> Fetch {
        match self {
            Question::Profile(uuid) => Fetch::Profiles(uuid),
            Question::DiscordName(uuid) => Fetch::Player(uuid),
            Question::Guild(uuid) => Fetch::Guild(uuid),
        }
    }

    fn of(fetch: &Fetch) -> Option<Self> {
        match fetch {
            Fetch::Profiles(uuid) => Some(Question::Profile(*uuid)),
            Fetch::Player(uuid) => Some(Question::DiscordName(*uuid)),
            Fetch::Guild(uuid) => Some(Question::Guild(*uuid)),
            Fetch::KeyCheck
            | Fetch::UuidOfName(_)
            | Fetch::UuidsOfNames(_)
            | Fetch::NameOfUuid(_)
            | Fetch::HypixelStatus
            | Fetch::HypixelMaintenance
            | Fetch::SkyBlockVersion
            | Fetch::Election
            | Fetch::Soopy { .. }
            | Fetch::ItemNames
            | Fetch::Bazaar
            | Fetch::LowestBins
            | Fetch::Coleweight(_)
            | Fetch::ColeweightLeaderboard
            | Fetch::ColeweightCosts => None,
        }
    }

    fn failed(self, text: String) -> Answer {
        match self {
            Question::Profile(uuid) => Answer::Profile(uuid, Err(text)),
            Question::DiscordName(uuid) => Answer::DiscordName(uuid, Err(text)),
            Question::Guild(_) => Answer::Guild(Err(text)),
        }
    }

    // The API gave the body at this time.
    fn answer(self, body: &str, at: Instant) -> Answer {
        let text = unavailable(&self.fetch());
        match self {
            Question::Profile(uuid) => Answer::Profile(
                uuid,
                match profiles_of(body, uuid) {
                    Profiles::NotAList => Err(text),
                    Profiles::NoProfile => Ok(None),
                    Profiles::Found(profile) => Ok(Some(profile)),
                },
            ),
            Question::DiscordName(uuid) => {
                let json: Value = serde_json::from_str(body).unwrap_or_default();
                let named = (json["success"] == Value::Bool(true))
                    .then(|| json["player"]["socialMedia"]["links"]["DISCORD"].as_str())
                    .map(|named| named.map(String::from))
                    .ok_or(text);
                Answer::DiscordName(uuid, named)
            }
            Question::Guild(_) => Answer::Guild(
                guild_of(body)
                    .map(|guild| GuildRead { guild, at })
                    .map_err(|()| text),
            ),
        }
    }
}

pub(super) enum Outcome {
    // For the fetch queue, which sends it once Hypixel's rate policy lets it go.
    Fetch(Fetch),
    Answer(Answer),
    Alert(String),
}

// Whether Hypixel accepts the API key, as the last lookup showed.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum KeyState {
    #[default]
    Unknown,
    Working,
    Rejected,
}

// A feature's entries that wait for a Hypixel answer about a UUID.
pub(super) struct Asking<T>(Vec<(PlayerUuid, T)>);

impl<T> Default for Asking<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<T> Asking<T> {
    // Before ask_hypixel, which answers a cached question at once.
    pub fn push(&mut self, uuid: PlayerUuid, entry: T) {
        self.0.push((uuid, entry));
    }

    pub fn collect(&mut self, uuid: PlayerUuid) -> Vec<T> {
        self.0
            .extract_if(.., |(asked, _)| *asked == uuid)
            .map(|(_, entry)| entry)
            .collect()
    }

    pub fn extract_if(&mut self, mut ends: impl FnMut(&T) -> bool) -> impl Iterator<Item = T> {
        self.0
            .extract_if(.., move |(_, entry)| ends(entry))
            .map(|(_, entry)| entry)
    }

    pub fn entries(&mut self) -> impl Iterator<Item = &mut T> {
        self.0.iter_mut().map(|(_, entry)| entry)
    }
}

#[derive(Default)]
pub struct Lookups {
    pub key: KeyState,
    cache: HashMap<Fetch, Cached>,
    // The fetches on their way, whose answers go to whoever asked.
    waiting: HashSet<Fetch>,
}

struct Cached {
    at: Instant,
    expires: Instant,
    body: String,
}

enum Profiles {
    NotAList,
    NoProfile,
    Found(Profile),
}

impl Lookups {
    pub fn ask(&mut self, question: Question, now: Instant) -> Vec<Outcome> {
        let fetch = question.fetch();
        if let Some(cached) = self.cache.get(&fetch)
            && now < cached.expires
        {
            return vec![Outcome::Answer(question.answer(&cached.body, cached.at))];
        }
        self.waiting.insert(fetch.clone());
        vec![Outcome::Fetch(fetch)]
    }

    // A check while one waits for its answer changes nothing.
    pub fn check_key(&mut self) -> Vec<Outcome> {
        if !self.waiting.insert(Fetch::KeyCheck) {
            return vec![];
        }
        vec![Outcome::Fetch(Fetch::KeyCheck)]
    }

    // Nobody waits for a key check, so it answers no question.
    pub fn fetched(&mut self, fetched: Fetched, now: Instant) -> Vec<Outcome> {
        let Fetched { fetch, result } = fetched;
        let asked = self.waiting.remove(&fetch);
        let question = Question::of(&fetch).filter(|_| asked);
        let failed: Vec<Outcome> = (question.into_iter())
            .map(|question| Outcome::Answer(question.failed(unavailable(&fetch))))
            .collect();
        let response = match result {
            Ok(response) => response,
            Err(_) => return failed,
        };
        match response.status {
            200 => {
                self.key = KeyState::Working;
                self.cache.retain(|_, cached| now < cached.expires);
                self.keep(&fetch, &response, now);
                (question.into_iter())
                    .map(|question| Outcome::Answer(question.answer(&response.body, now)))
                    .collect()
            }
            // One alert for each time the key stops working, not one for each lookup.
            403 => {
                let mut outcomes = Vec::new();
                if self.key != KeyState::Rejected {
                    outcomes.push(Outcome::Alert(format!(
                        "The Hypixel API refuses the API key, so lookups fail. Hypixel says: {}",
                        cause(&response.body)
                    )));
                }
                self.key = KeyState::Rejected;
                outcomes.extend(failed);
                outcomes
            }
            _ => failed,
        }
    }

    // A body that cannot answer a lookup is not cached, so the next lookup asks again.
    fn keep(&mut self, fetch: &Fetch, response: &ApiResponse, now: Instant) {
        let (ttl, usable) = match fetch {
            Fetch::Profiles(uuid) => (
                PROFILES_TTL,
                !matches!(profiles_of(&response.body, *uuid), Profiles::NotAList),
            ),
            Fetch::Guild(_) => (GUILD_TTL, guild_of(&response.body).is_ok()),
            // A member may have just set their Discord name in the game.
            // The player directory takes Mojang's answers.
            Fetch::Player(_)
            | Fetch::KeyCheck
            | Fetch::UuidOfName(_)
            | Fetch::UuidsOfNames(_)
            | Fetch::NameOfUuid(_)
            | Fetch::HypixelStatus
            | Fetch::HypixelMaintenance
            | Fetch::SkyBlockVersion
            | Fetch::Election
            | Fetch::Soopy { .. }
            | Fetch::ItemNames
            | Fetch::Bazaar
            | Fetch::LowestBins
            | Fetch::Coleweight(_)
            | Fetch::ColeweightLeaderboard
            | Fetch::ColeweightCosts => (Duration::ZERO, false),
        };
        if usable {
            let cached = Cached {
                at: now,
                expires: now + ttl,
                body: response.body.clone(),
            };
            self.cache.insert(fetch.clone(), cached);
        }
    }
}

fn cause(body: &str) -> String {
    serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|json| json["cause"].as_str().map(String::from))
        .unwrap_or_else(|| "no reason".into())
}

fn profiles_of(body: &str, uuid: PlayerUuid) -> Profiles {
    let Ok(json) = serde_json::from_str::<Value>(body) else {
        return Profiles::NotAList;
    };
    let profiles = match &json["profiles"] {
        _ if json["success"] != Value::Bool(true) => return Profiles::NotAList,
        Value::Null => return Profiles::NoProfile,
        Value::Array(profiles) => profiles,
        _ => return Profiles::NotAList,
    };
    // A member who left a co-op keeps a deleted member profile.
    let active = profiles.iter().filter(|profile| {
        let member = &profile["members"][uuid.as_str()];
        member.is_object() && member["profile"]["deletion_notice"].is_null()
    });
    let profile = active
        .clone()
        .find(|profile| profile["selected"] == Value::Bool(true))
        .or_else(|| active.clone().next());
    let Some(profile) = profile else {
        return Profiles::NoProfile;
    };
    let member_of = |profile: &Value| profile["members"][uuid.as_str()].clone();
    // Of two profiles with the same level, the one that the lookup commands read counts.
    let best = active
        .map(|other| {
            let level = skyblock_level(&other["members"][uuid.as_str()]);
            (level, std::ptr::eq(other, profile), other)
        })
        .max_by_key(|(level, looked_up, _)| (*level, *looked_up));
    let (best_level, _, best) = best.unwrap_or((0, true, profile));
    let name = profile["cute_name"]
        .as_str()
        .unwrap_or("an unnamed profile");
    Profiles::Found(Profile {
        name: name.to_string(),
        member: member_of(profile),
        bank: profile["banking"]["balance"]
            .as_f64()
            .map(|balance| balance as u64),
        best_level,
        best_member: member_of(best),
    })
}
