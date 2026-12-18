use std::collections::{HashSet, VecDeque};
use std::time::{Duration, Instant};

use super::{Action, Core};

// Mojang publishes no rate limit, and its responses show none. Community documentation gives
// 200 requests in 2 minutes, so the bridge sends at most 5 in 5 seconds: 120 in 2 minutes.
const BURST: usize = 5;
const WINDOW: Duration = Duration::from_secs(5);
// A throttle without a reset time pauses Hypixel fetches for this long.
const THROTTLE_PAUSE: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Fetch {
    // A player name in lowercase, for the Mojang API.
    UuidOfName(String),
    // A player UUID without dashes, for the player's name from the Mojang API.
    NameOfUuid(String),
    // A player UUID without dashes, for the Hypixel API.
    Profiles(String),
    // A player UUID without dashes, for the Discord name on the player's Hypixel profile.
    Player(String),
    // A small request that only shows whether Hypixel accepts the API key.
    KeyCheck,
    // The bridge account's UUID without dashes, for its guild.
    Guild(String),
    // The incidents on Hypixel's status page.
    HypixelStatus,
    // The SkyBlock skills resource, for the SkyBlock version in it.
    SkyBlockVersion,
}

// Where a fetch goes, which picks its rate policy.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Source {
    Mojang,
    // The Hypixel API with the API key.
    Hypixel,
    // Hypixel news needs no API key, so no rate policy holds it.
    News,
}

impl Fetch {
    pub fn source(&self) -> Source {
        match self {
            Fetch::UuidOfName(_) | Fetch::NameOfUuid(_) => Source::Mojang,
            Fetch::HypixelStatus | Fetch::SkyBlockVersion => Source::News,
            Fetch::Profiles(_) | Fetch::Player(_) | Fetch::KeyCheck | Fetch::Guild(_) => {
                Source::Hypixel
            }
        }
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

pub(super) fn unavailable(fetch: &Fetch) -> String {
    let api = match fetch.source() {
        Source::Mojang => "Mojang",
        Source::Hypixel | Source::News => "Hypixel",
    };
    format!("The {api} API is not available. Try again later.")
}

// The requests to Mojang and Hypixel, each held until the rate policy of its API lets it go.
#[derive(Default)]
pub(super) struct FetchQueue {
    // From the ask until the answer counts, so a second ask for the same fetch adds nothing.
    asked: HashSet<Fetch>,
    mojang: Mojang,
    hypixel: Hypixel,
}

#[derive(Default)]
struct Mojang {
    // A member may wait for a UUID, so the UUIDs go before the names, which nobody waits for.
    held: VecDeque<Fetch>,
    sent: VecDeque<Instant>,
}

#[derive(Default)]
struct Hypixel {
    held: VecDeque<Fetch>,
    paused_until: Option<Instant>,
    // The requests that Hypixel allows until the reset, as its last response said.
    remaining: Option<u32>,
    in_flight: u32,
}

impl FetchQueue {
    pub fn ask(&mut self, fetch: Fetch, now: Instant) -> Vec<Fetch> {
        if !self.asked.insert(fetch.clone()) {
            return vec![];
        }
        match fetch.source() {
            Source::News => return vec![fetch],
            Source::Hypixel => self.hypixel.held.push_back(fetch),
            Source::Mojang => {
                let held = &mut self.mojang.held;
                let at = match fetch {
                    Fetch::NameOfUuid(_) => held.len(),
                    _ => held
                        .iter()
                        .position(|held| matches!(held, Fetch::NameOfUuid(_)))
                        .unwrap_or(held.len()),
                };
                held.insert(at, fetch);
            }
        }
        self.tick(now)
    }

    // Counts the answer against the rate policy of its API. None when Hypixel throttled the
    // fetch: it goes again first once the pause ends.
    pub fn answered(&mut self, fetched: Fetched, now: Instant) -> Option<Fetched> {
        if fetched.fetch.source() == Source::Hypixel {
            let hypixel = &mut self.hypixel;
            hypixel.in_flight = hypixel.in_flight.saturating_sub(1);
            if let Ok(ApiResponse {
                rate_limit: Some(limit),
                ..
            }) = &fetched.result
            {
                hypixel.remaining = Some(limit.remaining);
                if limit.remaining == 0 {
                    hypixel.paused_until = Some(now + limit.reset);
                }
            }
            if matches!(&fetched.result, Ok(response) if response.status == 429) {
                if hypixel.paused_until.is_none_or(|until| until <= now) {
                    hypixel.paused_until = Some(now + THROTTLE_PAUSE);
                }
                hypixel.held.push_front(fetched.fetch);
                return None;
            }
        }
        self.asked.remove(&fetched.fetch);
        Some(fetched)
    }

    pub fn tick(&mut self, now: Instant) -> Vec<Fetch> {
        let mojang = &mut self.mojang;
        while mojang
            .sent
            .front()
            .is_some_and(|at| now.duration_since(*at) >= WINDOW)
        {
            mojang.sent.pop_front();
        }
        let mut fetches = Vec::new();
        while mojang.sent.len() < BURST
            && let Some(fetch) = mojang.held.pop_front()
        {
            mojang.sent.push_back(now);
            fetches.push(fetch);
        }
        let hypixel = &mut self.hypixel;
        if hypixel
            .paused_until
            .take_if(|until| now >= *until)
            .is_some()
        {
            hypixel.remaining = None;
        }
        // Fetches already in flight count against the limit, so a new one waits while
        // Hypixel allows no more requests than are on the way.
        while hypixel.paused_until.is_none()
            && hypixel
                .remaining
                .is_none_or(|remaining| remaining > hypixel.in_flight)
            && let Some(fetch) = hypixel.held.pop_front()
        {
            hypixel.in_flight += 1;
            fetches.push(fetch);
        }
        fetches
    }
}

impl Core {
    pub(super) fn fetch(&mut self, fetch: Fetch, now: Instant) -> Vec<Action> {
        let fetches = self.fetches.ask(fetch, now);
        fetches.into_iter().map(Action::Fetch).collect()
    }

    pub(super) fn fetch_tick(&mut self, now: Instant) -> Vec<Action> {
        let fetches = self.fetches.tick(now);
        fetches.into_iter().map(Action::Fetch).collect()
    }

    pub(super) fn fetched(&mut self, fetched: Fetched, now: Instant) -> Vec<Action> {
        let Some(fetched) = self.fetches.answered(fetched, now) else {
            return vec![];
        };
        let mut actions = match fetched.fetch.source() {
            Source::Mojang => self.directory_fetched(fetched, now),
            Source::News => self.news_fetched(fetched, now),
            Source::Hypixel => {
                let key = self.lookups.key;
                let outcomes = self.lookups.fetched(fetched, now);
                let mut actions = self.lookup_outcomes(outcomes, now);
                if self.lookups.key != key {
                    actions.extend(self.redraw_panels(|_| true));
                }
                actions
            }
        };
        actions.extend(self.fetch_tick(now));
        actions
    }
}
