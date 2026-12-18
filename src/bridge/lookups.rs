use std::collections::HashMap;
use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use serde_json::Value;

use super::PlayerUuid;
use super::Requester;
use super::directory::{Player, Unknown, Waiting};
use super::fetch_queue::{ApiResponse, Fetch, Fetched, unavailable};
use super::guild_api::{ApiGuild, members_of};
use super::join_cards::JoinCheck;
use super::lookup_answers::Lookup;

// Hypixel's API policy asks for caching of hours, and a switch to another profile
// shows after this long.
const PROFILES_TTL: Duration = Duration::from_secs(3600);
// Hypixel's API policy allows guild activity tracking with no more than one request
// for the same player an hour.
const GUILD_TTL: Duration = Duration::from_secs(3600);

pub struct Ask {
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
    AutoAccept(PlayerUuid),
    // The SkyBlock level for the card of a join request.
    JoinCard(JoinCheck),
    // The guild of the bridge account.
    Guild,
    // The SkyBlock level of a guild member by UUID, for automatic ranks.
    AutoRank(PlayerUuid),
}

impl Ask {
    fn failed(self, text: String) -> Outcome {
        let Ask {
            requester,
            player,
            purpose,
        } = self;
        match purpose {
            Purpose::Guild => Outcome::Guild(Err(text)),
            purpose => Outcome::Answer(
                Ask {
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
    pub uuid: PlayerUuid,
    pub profile: String,
    // The member's object in Hypixel's profile, which each lookup reads its fields from.
    pub member: Value,
}

pub enum Outcome {
    // For the fetch queue, which sends it once Hypixel's rate policy lets it go.
    Fetch(Fetch),
    Answer(Ask, Result<MemberProfile, String>),
    // The Hypixel profile of the UUID names the member's Discord account.
    Linked(Ask, PlayerUuid),
    // The Discord name on the Hypixel profile of the UUID, for an auto-link.
    Named(PlayerUuid, Option<String>),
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
    // A Hypixel fetch goes by UUID, which the player directory finds first.
    pub finding: Waiting<Ask>,
    cache: HashMap<Fetch, (Instant, String)>,
    waiting: HashMap<Fetch, Vec<Ask>>,
}

enum Profiles {
    NotAList,
    NoProfile,
    Found { member: Value, profile: String },
}

impl Lookups {
    pub fn uuid_found(
        &mut self,
        ask: Ask,
        found: Result<Player, Unknown>,
        now: Instant,
    ) -> Vec<Outcome> {
        let Player { uuid, name } = match found {
            Ok(player) => player,
            Err(unknown) => return vec![ask.failed(unknown.text())],
        };
        let next = match ask.purpose {
            Purpose::Link(_) => Fetch::Player(uuid),
            Purpose::Guild => Fetch::Guild(uuid),
            _ => Fetch::Profiles(uuid),
        };
        let ask = Ask {
            player: name,
            ..ask
        };
        self.need(next, ask, now)
    }

    // A check while one waits for its answer changes nothing.
    pub fn check_key(&mut self) -> Vec<Outcome> {
        if self.waiting.contains_key(&Fetch::KeyCheck) {
            return vec![];
        }
        self.waiting.insert(Fetch::KeyCheck, Vec::new());
        vec![Outcome::Fetch(Fetch::KeyCheck)]
    }

    pub fn fetched(&mut self, fetched: Fetched, now: Instant) -> Vec<Outcome> {
        let Fetched { fetch, result } = fetched;
        let asks = self.waiting.remove(&fetch).unwrap_or_default();
        self.answer(fetch, result, asks, now)
    }

    fn answer(
        &mut self,
        fetch: Fetch,
        result: Result<ApiResponse, String>,
        asks: Vec<Ask>,
        now: Instant,
    ) -> Vec<Outcome> {
        let response = match result {
            Ok(response) => response,
            Err(_) => return fail(asks, unavailable(&fetch)),
        };
        match response.status {
            200 => {
                self.key = KeyState::Working;
                self.cache.retain(|_, (expires, _)| now < *expires);
                // A body that cannot answer a lookup is not cached, so the next lookup asks again.
                let (ttl, usable) = match &fetch {
                    Fetch::Profiles(uuid) => (
                        PROFILES_TTL,
                        !matches!(profiles_of(&response.body, *uuid), Profiles::NotAList),
                    ),
                    Fetch::Guild(_) => (GUILD_TTL, members_of(&response.body).is_some()),
                    // A member may have just set their Discord name in the game.
                    // The player directory takes Mojang's answers.
                    Fetch::Player(_)
                    | Fetch::KeyCheck
                    | Fetch::UuidOfName(_)
                    | Fetch::NameOfUuid(_)
                    | Fetch::HypixelStatus
                    | Fetch::SkyBlockVersion => (Duration::ZERO, false),
                };
                if usable {
                    self.cache
                        .insert(fetch.clone(), (now + ttl, response.body.clone()));
                }
                asks.into_iter()
                    .flat_map(|ask| self.use_body(&fetch, &response.body, ask))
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
                outcomes.extend(fail(asks, unavailable(&fetch)));
                outcomes
            }
            _ => fail(asks, unavailable(&fetch)),
        }
    }

    fn need(&mut self, fetch: Fetch, ask: Ask, now: Instant) -> Vec<Outcome> {
        if let Some((expires, body)) = self.cache.get(&fetch)
            && now < *expires
        {
            let body = body.clone();
            return self.use_body(&fetch, &body, ask);
        }
        self.waiting.entry(fetch.clone()).or_default().push(ask);
        vec![Outcome::Fetch(fetch)]
    }

    fn use_body(&self, fetch: &Fetch, body: &str, ask: Ask) -> Vec<Outcome> {
        match fetch {
            Fetch::UuidOfName(_)
            | Fetch::NameOfUuid(_)
            | Fetch::HypixelStatus
            | Fetch::SkyBlockVersion => vec![],
            // Nobody waits for a key check, so it has no body to use.
            Fetch::KeyCheck => vec![],
            Fetch::Guild(_) => vec![Outcome::Guild(
                members_of(body)
                    .map(|members| ApiGuild { members })
                    .ok_or_else(|| unavailable(fetch)),
            )],
            Fetch::Player(uuid) => {
                let json: Value = serde_json::from_str(body).unwrap_or_default();
                if json["success"] != Value::Bool(true) {
                    return vec![Outcome::Answer(ask, Err(unavailable(fetch)))];
                }
                let named = json["player"]["socialMedia"]["links"]["DISCORD"].as_str();
                let username = match &ask.purpose {
                    Purpose::Link(LinkCheck::Auto) => {
                        let named = named.map(String::from);
                        return vec![Outcome::Named(*uuid, named)];
                    }
                    Purpose::Link(LinkCheck::Member { username, .. }) => Some(username.as_str()),
                    _ => None,
                };
                match named {
                    Some(named)
                        if username.is_some_and(|name| named.eq_ignore_ascii_case(name)) =>
                    {
                        vec![Outcome::Linked(ask, *uuid)]
                    }
                    Some(_) => {
                        let text = format!(
                            "{}'s Hypixel profile names another Discord account.",
                            ask.player
                        );
                        vec![Outcome::Answer(ask, Err(text))]
                    }
                    None => {
                        let text = format!(
                            "{}'s Hypixel profile names no Discord account. Set it in the game in the profile menu under Social Media, then try again.",
                            ask.player
                        );
                        vec![Outcome::Answer(ask, Err(text))]
                    }
                }
            }
            Fetch::Profiles(uuid) => {
                let answer = match profiles_of(body, *uuid) {
                    Profiles::NotAList => Err(unavailable(fetch)),
                    // A player without a profile has SkyBlock level 0.
                    Profiles::NoProfile if matches!(ask.purpose, Purpose::AutoRank(_)) => {
                        Ok(MemberProfile {
                            player: ask.player.clone(),
                            uuid: *uuid,
                            profile: String::new(),
                            member: Value::Null,
                        })
                    }
                    Profiles::NoProfile => Err(format!("{} has no SkyBlock profile.", ask.player)),
                    Profiles::Found { member, profile } => Ok(MemberProfile {
                        player: ask.player.clone(),
                        uuid: *uuid,
                        profile,
                        member,
                    }),
                };
                vec![Outcome::Answer(ask, answer)]
            }
        }
    }
}

fn fail(asks: Vec<Ask>, text: String) -> Vec<Outcome> {
    asks.into_iter()
        .map(|ask| ask.failed(text.clone()))
        .collect()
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
    let name = profile["cute_name"]
        .as_str()
        .unwrap_or("an unnamed profile");
    Profiles::Found {
        member: profile["members"][uuid.as_str()].clone(),
        profile: name.to_string(),
    }
}
