use std::collections::{HashMap, VecDeque};
use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use serde_json::Value;

use super::Requester;
use super::guild_api::{ApiGuild, members_of};
use super::join_cards::JoinCheck;
use super::lookup_answers::Lookup;

// Hypixel's API policy asks for caching of hours, and a switch to another profile
// shows after this long.
const PROFILES_TTL: Duration = Duration::from_secs(3600);
// Hypixel's API policy allows guild activity tracking with no more than one request
// for the same player an hour.
const GUILD_TTL: Duration = Duration::from_secs(3600);
// A throttle without a reset time pauses Hypixel fetches for this long.
const THROTTLE_PAUSE: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Fetch {
    // A player name in lowercase, for the Mojang API.
    Uuid(String),
    // A player UUID without dashes, for the player's name from the Mojang API.
    Name(String),
    // A player UUID without dashes, for the Hypixel API.
    Profiles(String),
    // A player UUID without dashes, for the Discord name on the player's Hypixel profile.
    Player(String),
    // A small request that only shows whether Hypixel accepts the API key.
    KeyCheck,
    // The bridge account's UUID without dashes, for its guild.
    Guild(String),
}

impl Fetch {
    // Hypixel's rate limit counts these fetches, and Mojang's does not.
    fn hypixel(&self) -> bool {
        matches!(
            self,
            Fetch::Profiles(_) | Fetch::Player(_) | Fetch::KeyCheck | Fetch::Guild(_)
        )
    }
}

#[derive(Debug, PartialEq)]
pub struct Fetched {
    pub fetch: Fetch,
    pub result: Result<ApiResponse, String>,
}

#[derive(Debug, PartialEq)]
pub struct ApiResponse {
    pub status: u16,
    pub body: String,
    pub rate_limit: Option<RateLimit>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RateLimit {
    pub remaining: u32,
    pub reset: Duration,
}

pub struct Waiter {
    // Nobody waits for an auto-link.
    pub requester: Option<Requester>,
    pub player: String,
    pub purpose: Purpose,
}

pub enum Purpose {
    // An answer from the selected profile, for a command.
    Lookup(Lookup),
    // A link check instead of a lookup.
    Link(LinkCheck),
    // The SkyBlock level of a join request, which auto-accept checks.
    AutoAccept,
    // The SkyBlock level for the card of a join request.
    JoinCard(JoinCheck),
    // The guild of the bridge account.
    Guild,
}

impl Waiter {
    fn failed(self, text: String) -> Outcome {
        let Waiter {
            requester,
            player,
            purpose,
        } = self;
        match purpose {
            Purpose::Guild => Outcome::Guild(Err(text)),
            purpose => Outcome::Answer(
                Waiter {
                    requester,
                    player,
                    purpose,
                },
                Err(text),
            ),
        }
    }
}

pub enum LinkCheck {
    // The Hypixel profile must name this Discord username.
    Member {
        member: NonZeroU64,
        username: String,
    },
    // An auto-link takes the Discord name that the Hypixel profile shows.
    Auto,
}

// A player's data on their selected profile.
pub struct MemberProfile {
    // As Mojang writes the name.
    pub player: String,
    pub profile: String,
    // The member's object in Hypixel's profile, which each lookup reads its fields from.
    pub member: Value,
}

pub enum Outcome {
    Fetch(Fetch),
    Answer(Waiter, Result<MemberProfile, String>),
    // The Hypixel profile names the member's Discord account.
    Linked(Waiter),
    // The Discord name on the player's Hypixel profile, for an auto-link.
    Named(Waiter, Option<String>),
    Alert(String),
    Guild(Result<ApiGuild, String>),
}

// Whether Hypixel accepts the API key, as the last lookup showed.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum KeyState {
    #[default]
    Unknown,
    Working,
    Rejected,
}

#[derive(Default)]
pub struct Lookups {
    pub key: KeyState,
    cache: HashMap<Fetch, (Instant, String)>,
    waiting: HashMap<Fetch, Vec<Waiter>>,
    held: VecDeque<Fetch>,
    paused_until: Option<Instant>,
    // The requests that Hypixel allows until the reset, as its last response said.
    remaining: Option<u32>,
    in_flight: u32,
}

enum Profiles {
    NotAList,
    NoProfile,
    Found { member: Value, profile: String },
}

impl Lookups {
    // The player is the name as the player directory knows it.
    pub fn uuid_found(
        &mut self,
        waiter: Waiter,
        player: String,
        uuid: Result<String, String>,
        now: Instant,
    ) -> Vec<Outcome> {
        let uuid = match uuid {
            Ok(uuid) => uuid,
            Err(text) => return vec![waiter.failed(text)],
        };
        let next = match waiter.purpose {
            Purpose::Link(_) => Fetch::Player(uuid),
            Purpose::Guild => Fetch::Guild(uuid),
            _ => Fetch::Profiles(uuid),
        };
        let waiter = Waiter { player, ..waiter };
        self.need(next, waiter, now)
    }

    pub fn tick(&mut self, now: Instant) -> Vec<Outcome> {
        if self.paused_until.take_if(|until| now >= *until).is_none() {
            return vec![];
        }
        self.remaining = None;
        self.release(now)
    }

    // Fetches already in flight count against the limit, so a new one waits while
    // Hypixel allows no more requests than are on the way.
    fn may_send(&self, now: Instant) -> bool {
        self.paused_until.is_none_or(|until| now >= until)
            && self
                .remaining
                .is_none_or(|remaining| remaining > self.in_flight)
    }

    // A check while one waits for its answer changes nothing.
    pub fn check_key(&mut self, now: Instant) -> Vec<Outcome> {
        if self.waiting.contains_key(&Fetch::KeyCheck) {
            return vec![];
        }
        self.waiting.insert(Fetch::KeyCheck, Vec::new());
        self.held.push_back(Fetch::KeyCheck);
        self.release(now)
    }

    fn release(&mut self, now: Instant) -> Vec<Outcome> {
        let mut outcomes = Vec::new();
        while self.may_send(now)
            && let Some(fetch) = self.held.pop_front()
        {
            self.in_flight += 1;
            outcomes.push(Outcome::Fetch(fetch));
        }
        outcomes
    }

    pub fn fetched(&mut self, fetched: Fetched, now: Instant) -> Vec<Outcome> {
        let Fetched { fetch, result } = fetched;
        let waiters = self.waiting.remove(&fetch).unwrap_or_default();
        let mut outcomes = Vec::new();
        if fetch.hypixel() {
            self.in_flight = self.in_flight.saturating_sub(1);
            if let Ok(ApiResponse {
                rate_limit: Some(limit),
                ..
            }) = &result
            {
                self.remaining = Some(limit.remaining);
                if limit.remaining == 0 {
                    self.paused_until = Some(now + limit.reset);
                }
            }
        }
        outcomes.extend(self.answer(fetch, result, waiters, now));
        outcomes.extend(self.release(now));
        outcomes
    }

    fn answer(
        &mut self,
        fetch: Fetch,
        result: Result<ApiResponse, String>,
        waiters: Vec<Waiter>,
        now: Instant,
    ) -> Vec<Outcome> {
        let response = match result {
            Ok(response) => response,
            Err(_) => return fail(waiters, unavailable(&fetch)),
        };
        match (&fetch, response.status) {
            (_, 200) => {
                if fetch.hypixel() {
                    self.key = KeyState::Working;
                }
                self.cache.retain(|_, (expires, _)| now < *expires);
                // A body that cannot answer a lookup is not cached, so the next lookup asks again.
                let (ttl, usable) = match &fetch {
                    Fetch::Profiles(uuid) => (
                        PROFILES_TTL,
                        !matches!(profiles_of(&response.body, uuid), Profiles::NotAList),
                    ),
                    Fetch::Guild(_) => (GUILD_TTL, members_of(&response.body).is_some()),
                    // A member may have just set their Discord name in the game.
                    // The player directory takes Mojang's answers.
                    Fetch::Player(_) | Fetch::KeyCheck | Fetch::Uuid(_) | Fetch::Name(_) => {
                        (Duration::ZERO, false)
                    }
                };
                if usable {
                    self.cache
                        .insert(fetch.clone(), (now + ttl, response.body.clone()));
                }
                waiters
                    .into_iter()
                    .flat_map(|waiter| self.use_body(&fetch, &response.body, waiter))
                    .collect()
            }
            (_, 429) if fetch.hypixel() => {
                if self.paused_until.is_none_or(|until| until <= now) {
                    self.paused_until = Some(now + THROTTLE_PAUSE);
                }
                self.waiting.insert(fetch.clone(), waiters);
                self.held.push_front(fetch);
                vec![]
            }
            // One alert for each time the key stops working, not one for each lookup.
            (_, 403) if fetch.hypixel() => {
                let mut outcomes = Vec::new();
                if self.key != KeyState::Rejected {
                    outcomes.push(Outcome::Alert(format!(
                        "The Hypixel API refuses the API key, so lookups fail. Hypixel says: {}",
                        cause(&response.body)
                    )));
                }
                self.key = KeyState::Rejected;
                outcomes.extend(fail(waiters, unavailable(&fetch)));
                outcomes
            }
            _ => fail(waiters, unavailable(&fetch)),
        }
    }

    fn need(&mut self, fetch: Fetch, waiter: Waiter, now: Instant) -> Vec<Outcome> {
        if let Some((expires, body)) = self.cache.get(&fetch)
            && now < *expires
        {
            let body = body.clone();
            return self.use_body(&fetch, &body, waiter);
        }
        let waiters = self.waiting.entry(fetch.clone()).or_default();
        waiters.push(waiter);
        if waiters.len() > 1 {
            return vec![];
        }
        self.held.push_back(fetch);
        self.release(now)
    }

    fn use_body(&self, fetch: &Fetch, body: &str, waiter: Waiter) -> Vec<Outcome> {
        match fetch {
            Fetch::Uuid(_) | Fetch::Name(_) => vec![],
            // Nobody waits for a key check, so it has no body to use.
            Fetch::KeyCheck => vec![],
            Fetch::Guild(account) => vec![Outcome::Guild(
                members_of(body)
                    .map(|members| ApiGuild {
                        account: account.clone(),
                        members,
                    })
                    .ok_or_else(|| unavailable(fetch)),
            )],
            Fetch::Player(_) => {
                let json: Value = serde_json::from_str(body).unwrap_or_default();
                if json["success"] != Value::Bool(true) {
                    return vec![Outcome::Answer(waiter, Err(unavailable(fetch)))];
                }
                let named = json["player"]["socialMedia"]["links"]["DISCORD"].as_str();
                let username = match &waiter.purpose {
                    Purpose::Link(LinkCheck::Auto) => {
                        let named = named.map(String::from);
                        return vec![Outcome::Named(waiter, named)];
                    }
                    Purpose::Link(LinkCheck::Member { username, .. }) => Some(username.as_str()),
                    _ => None,
                };
                match named {
                    Some(named)
                        if username.is_some_and(|name| named.eq_ignore_ascii_case(name)) =>
                    {
                        vec![Outcome::Linked(waiter)]
                    }
                    Some(_) => {
                        let text = format!(
                            "{}'s Hypixel profile names another Discord account.",
                            waiter.player
                        );
                        vec![Outcome::Answer(waiter, Err(text))]
                    }
                    None => {
                        let text = format!(
                            "{}'s Hypixel profile names no Discord account. Set it in the game in the profile menu under Social Media, then try again.",
                            waiter.player
                        );
                        vec![Outcome::Answer(waiter, Err(text))]
                    }
                }
            }
            Fetch::Profiles(uuid) => {
                let answer = match profiles_of(body, uuid) {
                    Profiles::NotAList => Err(unavailable(fetch)),
                    Profiles::NoProfile => {
                        Err(format!("{} has no SkyBlock profile.", waiter.player))
                    }
                    Profiles::Found { member, profile } => Ok(MemberProfile {
                        player: waiter.player.clone(),
                        profile,
                        member,
                    }),
                };
                vec![Outcome::Answer(waiter, answer)]
            }
        }
    }
}

fn fail(waiters: Vec<Waiter>, text: String) -> Vec<Outcome> {
    waiters
        .into_iter()
        .map(|waiter| waiter.failed(text.clone()))
        .collect()
}

pub(super) fn unavailable(fetch: &Fetch) -> String {
    let api = match fetch {
        Fetch::Uuid(_) | Fetch::Name(_) => "Mojang",
        Fetch::Profiles(_) | Fetch::Player(_) | Fetch::KeyCheck | Fetch::Guild(_) => "Hypixel",
    };
    format!("The {api} API is not available. Try again later.")
}

fn cause(body: &str) -> String {
    serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|json| json["cause"].as_str().map(String::from))
        .unwrap_or_else(|| "no reason".into())
}

pub fn player_of(body: &str) -> Option<(String, String)> {
    let json: Value = serde_json::from_str(body).ok()?;
    let uuid = json["id"].as_str()?;
    let name = json["name"].as_str()?;
    (uuid.len() == 32 && uuid.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .then(|| (uuid.to_ascii_lowercase(), name.to_string()))
}

fn profiles_of(body: &str, uuid: &str) -> Profiles {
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
        let member = &profile["members"][uuid];
        member.is_object() && member["profile"]["deletion_notice"].is_null()
    });
    let profile = active
        .clone()
        .find(|profile| profile["selected"] == Value::Bool(true))
        .or_else(|| active.clone().next());
    let Some(profile) = profile else {
        return Profiles::NoProfile;
    };
    let name = profile["cute_name"]
        .as_str()
        .unwrap_or("an unnamed profile");
    Profiles::Found {
        member: profile["members"][uuid].clone(),
        profile: name.to_string(),
    }
}
