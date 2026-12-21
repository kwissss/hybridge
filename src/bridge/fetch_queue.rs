use std::collections::{HashSet, VecDeque};
use std::time::{Duration, Instant};

use super::{Action, Core, PlayerUuid};

// Mojang publishes no rate limit, and its responses show none. Community documentation gives
// 200 requests in 2 minutes, so the bridge sends at most 5 in 5 seconds: 120 in 2 minutes.
const BURST: usize = 5;
// Lookups in the background take at most 4 of the 5, so a lookup that somebody waits for goes
// out at once.
const BACKGROUND_BURST: usize = 4;
const WINDOW: Duration = Duration::from_secs(5);
// Mojang's bulk lookup refuses more names than this.
const BULK_NAMES: usize = 10;
// A throttle without a reset time pauses Hypixel fetches for this long.
const THROTTLE_PAUSE: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Fetch {
    // A player name in lowercase, for the Mojang API.
    UuidOfName(String),
    // 2 to 10 player names in lowercase, for the Mojang API, which leaves out a name that no
    // player has. Only lookups in the background go out together.
    UuidsOfNames(Vec<String>),
    // A player UUID, for the player's name from the Mojang API.
    NameOfUuid(PlayerUuid),
    // A player UUID, for the Hypixel API.
    Profiles(PlayerUuid),
    // A player UUID, for the Discord name on the player's Hypixel profile.
    Player(PlayerUuid),
    // A small request that only shows whether Hypixel accepts the API key.
    KeyCheck,
    // The bridge account's UUID, for its guild.
    Guild(PlayerUuid),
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
            Fetch::UuidOfName(_) | Fetch::UuidsOfNames(_) | Fetch::NameOfUuid(_) => Source::Mojang,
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
    // The lookups that somebody waits for: a person, a chat line, a command, a notification, or
    // a card. They go in the order of their asks, before every lookup in the background.
    held: VecDeque<Fetch>,
    // The lookups that nobody waits for, such as the names of the member list.
    background: VecDeque<Fetch>,
    sent: VecDeque<Instant>,
}

impl Mojang {
    fn next_in_background(&mut self) -> Option<Fetch> {
        let fetch = self.background.pop_front()?;
        let Fetch::UuidOfName(name) = fetch else {
            return Some(fetch);
        };
        let mut names = vec![name];
        while names.len() < BULK_NAMES
            && let Some(at) =
                (self.background.iter()).position(|waiting| matches!(waiting, Fetch::UuidOfName(_)))
            && let Some(Fetch::UuidOfName(name)) = self.background.remove(at)
        {
            names.push(name);
        }
        Some(match <[String; 1]>::try_from(names) {
            Ok([name]) => Fetch::UuidOfName(name),
            Err(names) => Fetch::UuidsOfNames(names),
        })
    }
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
            // A lookup in the background goes up once somebody waits for it.
            let background = &mut self.mojang.background;
            let Some(at) = background.iter().position(|held| *held == fetch) else {
                return vec![];
            };
            background.remove(at);
        }
        match fetch.source() {
            Source::News => return vec![fetch],
            Source::Hypixel => self.hypixel.held.push_back(fetch),
            Source::Mojang => self.mojang.held.push_back(fetch),
        }
        self.tick(now)
    }

    // Only for a Mojang lookup. It goes out at the next tick, with the names asked before it.
    pub fn ask_in_background(&mut self, fetch: Fetch) {
        if self.asked.insert(fetch.clone()) {
            self.mojang.background.push_back(fetch);
        }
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
        match &fetched.fetch {
            Fetch::UuidsOfNames(names) => {
                for name in names {
                    self.asked.remove(&Fetch::UuidOfName(name.clone()));
                }
            }
            fetch => {
                self.asked.remove(fetch);
            }
        }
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
            && let Some(fetch) = mojang.held.pop_front().or_else(|| {
                (mojang.sent.len() < BACKGROUND_BURST)
                    .then(|| mojang.next_in_background())
                    .flatten()
            })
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

    pub(super) fn fetch_in_background(&mut self, fetch: Fetch) {
        self.fetches.ask_in_background(fetch);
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
                let outcomes = self.lookups.fetched(fetched, now);
                self.hypixel_outcomes(outcomes, now)
            }
        };
        actions.extend(self.fetch_tick(now));
        actions
    }
}
