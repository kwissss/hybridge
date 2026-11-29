use std::collections::{HashMap, VecDeque};
use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use serde_json::Value;

use super::commands::{self, SkyBlockLevel, level_embed, level_line};
use super::embeds::{RED, alert};
use super::{Action, Caller, Core, Requester, Response};

// Mojang lets another player take a changed name only after 37 days, so a cached
// name never points at the wrong player.
const UUID_TTL: Duration = Duration::from_secs(14 * 24 * 3600);
// Hypixel's API policy asks for caching of hours, and a switch to another profile
// shows after this long.
const PROFILES_TTL: Duration = Duration::from_secs(3600);
// A throttle without a reset time pauses Hypixel fetches for this long.
const THROTTLE_PAUSE: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Fetch {
    // A player name in lowercase, for the Mojang API.
    Uuid(String),
    // A player UUID without dashes, for the Hypixel API.
    Profiles(String),
    // A player UUID without dashes, for the Discord name on the player's Hypixel profile.
    Player(String),
}

impl Fetch {
    // Hypixel's rate limit counts these fetches, and Mojang's does not.
    fn hypixel(&self) -> bool {
        matches!(self, Fetch::Profiles(_) | Fetch::Player(_))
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
    pub requester: Requester,
    pub player: String,
    // A link check instead of a lookup.
    pub link: Option<LinkCheck>,
}

pub struct LinkCheck {
    pub member: NonZeroU64,
    // The Discord username, which the Hypixel profile must name.
    pub username: String,
}

pub enum Outcome {
    Fetch(Fetch),
    Answer(Waiter, Result<SkyBlockLevel, String>),
    // The Hypixel profile names the member's Discord account.
    Linked(Waiter),
    Alert(String),
}

#[derive(Default)]
pub struct Lookups {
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
    Found { experience: u64, profile: String },
}

impl Lookups {
    pub fn start(
        &mut self,
        player: String,
        requester: Requester,
        link: Option<LinkCheck>,
        now: Instant,
    ) -> Vec<Outcome> {
        let waiter = Waiter {
            requester,
            player,
            link,
        };
        if !commands::valid_player_name(&waiter.player) {
            return vec![Outcome::Answer(
                waiter,
                Err("That is not a valid player name.".into()),
            )];
        }
        let fetch = Fetch::Uuid(waiter.player.to_ascii_lowercase());
        self.need(fetch, waiter, now)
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
                self.cache.retain(|_, (expires, _)| now < *expires);
                // A body that cannot answer a lookup is not cached, so the next lookup asks again.
                let (ttl, usable) = match &fetch {
                    Fetch::Uuid(_) => (UUID_TTL, player_of(&response.body).is_some()),
                    Fetch::Profiles(uuid) => (
                        PROFILES_TTL,
                        !matches!(profiles_of(&response.body, uuid), Profiles::NotAList),
                    ),
                    // A member may have just set their Discord name in the game.
                    Fetch::Player(_) => (Duration::ZERO, false),
                };
                if usable {
                    self.cache
                        .insert(fetch.clone(), (now + ttl, response.body.clone()));
                }
                waiters
                    .into_iter()
                    .flat_map(|waiter| self.use_body(&fetch, &response.body, waiter, now))
                    .collect()
            }
            (Fetch::Uuid(_), 404) => waiters
                .into_iter()
                .map(|waiter| {
                    let text = format!("No player is named {}.", waiter.player);
                    Outcome::Answer(waiter, Err(text))
                })
                .collect(),
            (_, 429) if fetch.hypixel() => {
                if self.paused_until.is_none_or(|until| until <= now) {
                    self.paused_until = Some(now + THROTTLE_PAUSE);
                }
                self.waiting.insert(fetch.clone(), waiters);
                self.held.push_front(fetch);
                vec![]
            }
            (_, 403) if fetch.hypixel() => {
                let mut outcomes = vec![Outcome::Alert(format!(
                    "The Hypixel API refuses the API key, so lookups fail. Hypixel says: {}",
                    cause(&response.body)
                ))];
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
            return self.use_body(&fetch, &body, waiter, now);
        }
        let waiters = self.waiting.entry(fetch.clone()).or_default();
        waiters.push(waiter);
        if waiters.len() > 1 {
            return vec![];
        }
        if fetch.hypixel() {
            self.held.push_back(fetch);
            return self.release(now);
        }
        vec![Outcome::Fetch(fetch)]
    }

    fn use_body(
        &mut self,
        fetch: &Fetch,
        body: &str,
        waiter: Waiter,
        now: Instant,
    ) -> Vec<Outcome> {
        match fetch {
            Fetch::Uuid(_) => match player_of(body) {
                Some((uuid, player)) => {
                    let next = if waiter.link.is_some() {
                        Fetch::Player(uuid)
                    } else {
                        Fetch::Profiles(uuid)
                    };
                    self.need(next, Waiter { player, ..waiter }, now)
                }
                None => vec![Outcome::Answer(waiter, Err(unavailable(fetch)))],
            },
            Fetch::Player(_) => {
                let json: Value = serde_json::from_str(body).unwrap_or_default();
                if json["success"] != Value::Bool(true) {
                    return vec![Outcome::Answer(waiter, Err(unavailable(fetch)))];
                }
                let named = json["player"]["socialMedia"]["links"]["DISCORD"].as_str();
                let username = waiter.link.as_ref().map(|link| link.username.as_str());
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
                    Profiles::Found {
                        experience,
                        profile,
                    } => Ok(SkyBlockLevel {
                        player: waiter.player.clone(),
                        experience,
                        profile,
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
        .map(|waiter| Outcome::Answer(waiter, Err(text.clone())))
        .collect()
}

fn unavailable(fetch: &Fetch) -> String {
    let api = match fetch {
        Fetch::Uuid(_) => "Mojang",
        Fetch::Profiles(_) | Fetch::Player(_) => "Hypixel",
    };
    format!("The {api} API is not available. Try again later.")
}

fn cause(body: &str) -> String {
    serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|json| json["cause"].as_str().map(String::from))
        .unwrap_or_else(|| "no reason".into())
}

fn player_of(body: &str) -> Option<(String, String)> {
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
    let experience = profile["members"][uuid]["leveling"]["experience"]
        .as_f64()
        .unwrap_or(0.0);
    let name = profile["cute_name"]
        .as_str()
        .unwrap_or("an unnamed profile");
    Profiles::Found {
        experience: experience as u64,
        profile: name.to_string(),
    }
}

impl Core {
    pub(super) fn start_level(
        &mut self,
        argument: Option<String>,
        caller: Caller,
        requester: Requester,
        now: Instant,
    ) -> Vec<Action> {
        // Only a prefix command from Discord can name no player, as a slash command requires one.
        let player = match (argument, caller) {
            (Some(player), _) | (None, Caller::Game(player)) => player,
            (None, Caller::Discord(_)) => {
                let text = format!(
                    "Name a player, for example {}level PolarBlunk.",
                    self.settings.command_prefix
                );
                return self.level_failure(requester, text, now);
            }
        };
        if !self.settings.lookups {
            let text = "Lookups are not configured on this bridge.";
            return self.level_failure(requester, text.into(), now);
        }
        let mut actions = Vec::new();
        if let Requester::Slash(interaction, _) = &requester {
            actions.push(Action::Respond {
                interaction: interaction.clone(),
                response: Response::Deferred { ephemeral: false },
            });
        }
        let outcomes = self.lookups.start(player, requester, None, now);
        actions.extend(self.lookup_outcomes(outcomes, now));
        actions
    }

    fn level_failure(&mut self, requester: Requester, text: String, now: Instant) -> Vec<Action> {
        match requester {
            Requester::Game(chat) => self.reply_in_game(chat, text, now),
            Requester::Slash(interaction, chat) => {
                let embed = commands::failure_embed(commands::LEVEL.title, &text);
                self.answer_in_game(chat, text);
                vec![Action::Respond {
                    interaction,
                    response: Response::Embed {
                        embed,
                        ephemeral: false,
                    },
                }]
            }
        }
    }

    // A slash lookup is always deferred, so its answer edits the first response.
    pub(super) fn lookup_outcomes(&mut self, outcomes: Vec<Outcome>, now: Instant) -> Vec<Action> {
        let mut actions = Vec::new();
        for outcome in outcomes {
            match outcome {
                Outcome::Fetch(fetch) => actions.push(Action::Fetch(fetch)),
                Outcome::Alert(text) => actions.push(Action::Alert(alert(text, RED))),
                Outcome::Linked(waiter) => actions.extend(self.linked_by_profile(waiter)),
                Outcome::Answer(waiter, Err(text)) if waiter.link.is_some() => {
                    if let Requester::Slash(interaction, _) = waiter.requester {
                        actions.push(Action::EditResponse {
                            token: interaction.token,
                            embed: commands::failure_embed(commands::LINK.title, &text),
                        });
                    }
                }
                Outcome::Answer(waiter, answer) => {
                    let text = match &answer {
                        Ok(level) => level_line(level),
                        Err(text) => text.clone(),
                    };
                    actions.extend(match waiter.requester {
                        Requester::Game(chat) => self.reply_in_game(chat, text, now),
                        Requester::Slash(interaction, chat) => {
                            self.answer_in_game(chat, text);
                            vec![Action::EditResponse {
                                token: interaction.token,
                                embed: match &answer {
                                    Ok(level) => level_embed(level),
                                    Err(text) => {
                                        commands::failure_embed(commands::LEVEL.title, text)
                                    }
                                },
                            }]
                        }
                    })
                }
            }
        }
        actions
    }
}
