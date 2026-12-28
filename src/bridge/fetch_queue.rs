use std::collections::{HashMap, HashSet, VecDeque};
use std::time::{Duration, Instant};

use super::bestiary::Bestiary;
use super::collections::Collections;
use super::hypixel_news::Listed;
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
// A Mojang throttle without Retry-After pauses Mojang fetches for this long.
const MOJANG_PAUSE: Duration = Duration::from_secs(60);
// A throttle of Soopy or ninjune.dev without Retry-After stops the requests to it for this long.
const OUTSIDE_PAUSE: Duration = Duration::from_secs(60);
// A Hypixel fetch that nobody waits for goes again after a 5xx, a timeout, or a connection
// error, once after each of these waits.
const RETRY_DELAYS: [Duration; 3] = [
    Duration::from_secs(30),
    Duration::from_secs(120),
    Duration::from_secs(300),
];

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
    // A player UUID, for the Discord name and the last logout on the player's Hypixel profile.
    Player(PlayerUuid),
    // A player UUID, for whether the player is online on Hypixel, and in which game.
    OnlineStatus(PlayerUuid),
    // A small request that only shows whether Hypixel accepts the API key.
    KeyCheck,
    // The bridge account's UUID, for its guild.
    Guild(PlayerUuid),
    // The incidents on Hypixel's status page.
    HypixelStatus,
    // The scheduled maintenance on Hypixel's status page, which its incidents leave out.
    HypixelMaintenance,
    // The SkyBlock skills resource, for the SkyBlock version in it.
    SkyBlockVersion,
    // The mayor of SkyBlock, and the election while voting is open.
    Election,
    // A command that soopy.dev answers, with its arguments, and the name of the player who asks.
    Soopy { user: String, command: String },
    // The names of all SkyBlock items by ID.
    ItemNames,
    // The prices of all bazaar products.
    Bazaar,
    // The lowest BIN of all items on the auction house, from a service that is not Hypixel's.
    LowestBins,
    // The families of the bestiary with their mob IDs, from a repository on GitHub.
    BestiaryFamilies,
    // The SkyBlock collections with the amounts that their tiers need.
    Collections,
    // A player UUID, for the player's coleweight from ninjune.dev.
    Coleweight(PlayerUuid),
    // The weights of the first 5,000 places on the leaderboard of ninjune.dev.
    ColeweightLeaderboard,
    // What a coleweight counts for each thing that a player does, from ninjune.dev.
    ColeweightCosts,
}

// Where a fetch goes, which picks its rate policy.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Source {
    Mojang,
    // The Hypixel API with the API key.
    Hypixel,
    // Hypixel news needs no API key, so no rate policy holds it.
    News,
    // An outside service, whose commands fail while it throttles the bridge.
    Soopy,
    // The item names and the price tables. They need no API key, and the prices send each one at
    // most once a minute.
    Prices,
    // A list that a lookup reads on demand and keeps for a day. It needs no API key, and the lookup
    // sends it at most once a minute. With what the list holds, as an answer names it.
    Lists(&'static str),
    // An outside service, whose reads fail while it throttles the bridge.
    Coleweight,
}

impl Fetch {
    pub fn source(&self) -> Source {
        match self {
            Fetch::UuidOfName(_) | Fetch::UuidsOfNames(_) | Fetch::NameOfUuid(_) => Source::Mojang,
            Fetch::HypixelStatus
            | Fetch::HypixelMaintenance
            | Fetch::SkyBlockVersion
            | Fetch::Election => Source::News,
            Fetch::Profiles(_)
            | Fetch::Player(_)
            | Fetch::OnlineStatus(_)
            | Fetch::KeyCheck
            | Fetch::Guild(_) => Source::Hypixel,
            Fetch::Soopy { .. } => Source::Soopy,
            Fetch::ItemNames | Fetch::Bazaar | Fetch::LowestBins => Source::Prices,
            Fetch::BestiaryFamilies => Source::Lists("bestiary families"),
            Fetch::Collections => Source::Lists("collections"),
            Fetch::Coleweight(_) | Fetch::ColeweightLeaderboard | Fetch::ColeweightCosts => {
                Source::Coleweight
            }
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct Fetched {
    pub fetch: Fetch,
    pub result: Result<ApiResponse, String>,
}

impl Fetched {
    // None for a failed read.
    fn body(&self) -> Option<&str> {
        match &self.result {
            Ok(response) if response.status == 200 => Some(&response.body),
            _ => None,
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct ApiResponse {
    pub status: u16,
    pub body: String,
    pub rate_limit: Option<RateLimit>,
    // The wait that a throttle's Retry-After header gives.
    pub retry_after: Option<Duration>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RateLimit {
    pub remaining: u32,
    pub reset: Duration,
}

pub(super) fn unavailable(fetch: &Fetch) -> String {
    if *fetch == Fetch::LowestBins {
        return "The auction prices are not available. Try again later.".into();
    }
    let api = match fetch.source() {
        Source::Mojang => "Mojang",
        Source::Hypixel | Source::News | Source::Prices => "Hypixel",
        Source::Soopy => return "Soopy didn't answer. Try again later.".into(),
        Source::Lists(entries) => {
            return format!("The list of {entries} is not available. Try again later.");
        }
        Source::Coleweight => {
            return "The coleweight service didn't answer. Try again later.".into();
        }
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
    soopy_paused_until: Option<Instant>,
    coleweight_paused_until: Option<Instant>,
}

#[derive(Default)]
struct Mojang {
    // The lookups that somebody waits for: a person, a chat line, a command, a notification, or
    // a card. They go in the order of their asks, before every lookup in the background.
    held: VecDeque<Fetch>,
    // The lookups that nobody waits for, such as the names of the member list.
    background: VecDeque<Fetch>,
    // The lookups in the background on the way, so a throttled one goes back among them.
    sent_in_background: HashSet<Fetch>,
    sent: VecDeque<Instant>,
    paused_until: Option<Instant>,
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
    // The fetches that nobody waits for, with their failed tries so far.
    background: HashMap<Fetch, usize>,
    // A failed fetch in the background, with when it goes again.
    retrying: Vec<(Instant, Fetch)>,
    paused_until: Option<Instant>,
    // The requests that Hypixel allows until the reset, as its last response said.
    remaining: Option<u32>,
    in_flight: u32,
}

impl FetchQueue {
    pub fn ask(&mut self, fetch: Fetch, now: Instant) -> Vec<Fetch> {
        if !self.asked.insert(fetch.clone()) {
            // A fetch in the background goes up once somebody waits for it, and a failure of it
            // then counts at once.
            self.hypixel.background.remove(&fetch);
            self.mojang.sent_in_background.remove(&fetch);
            let background = &mut self.mojang.background;
            let retrying = &mut self.hypixel.retrying;
            if let Some(at) = background.iter().position(|held| *held == fetch) {
                background.remove(at);
            } else if let Some(at) = retrying.iter().position(|(_, held)| *held == fetch) {
                retrying.remove(at);
            } else {
                return vec![];
            }
        }
        match fetch.source() {
            Source::News
            | Source::Soopy
            | Source::Prices
            | Source::Lists(_)
            | Source::Coleweight => {
                return vec![fetch];
            }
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

    // Only for a Hypixel fetch that nobody waits for. It goes again after a short failure.
    pub fn ask_hypixel_in_background(&mut self, fetch: Fetch, now: Instant) -> Vec<Fetch> {
        if !self.asked.insert(fetch.clone()) {
            return vec![];
        }
        self.hypixel.background.insert(fetch.clone(), 0);
        self.hypixel.held.push_back(fetch);
        self.tick(now)
    }

    // Counts the answer against the rate policy of its API. None when Hypixel or Mojang
    // throttled the fetch: once the pause ends, it goes again first, but a lookup in the
    // background stays behind the lookups that somebody waits for. None also when a fetch that
    // nobody waits for failed and has a try left.
    pub fn answered(&mut self, fetched: Fetched, now: Instant) -> Option<Fetched> {
        if fetched.fetch.source() == Source::Mojang {
            let mojang = &mut self.mojang;
            let in_background = mojang.sent_in_background.remove(&fetched.fetch);
            if let Ok(response) = &fetched.result
                && response.status == 429
            {
                let until = now + response.retry_after.unwrap_or(MOJANG_PAUSE);
                mojang.paused_until = mojang.paused_until.max(Some(until));
                if in_background {
                    mojang.background.push_front(fetched.fetch);
                } else {
                    mojang.held.push_front(fetched.fetch);
                }
                return None;
            }
        }
        // The player who asked gets a failure at once, so a throttled command does not go again.
        let paused_until = match fetched.fetch.source() {
            Source::Soopy => Some(&mut self.soopy_paused_until),
            Source::Coleweight => Some(&mut self.coleweight_paused_until),
            _ => None,
        };
        if let Some(paused_until) = paused_until
            && let Ok(response) = &fetched.result
            && response.status == 429
        {
            // A wait past the end of the clock counts as none.
            let until = (response.retry_after)
                .and_then(|wait| now.checked_add(wait))
                .unwrap_or(now + OUTSIDE_PAUSE);
            *paused_until = (*paused_until).max(Some(until));
        }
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
            let short_failure = match &fetched.result {
                Ok(response) => (500..600).contains(&response.status),
                Err(_) => true,
            };
            if let Some(tries) = hypixel.background.get_mut(&fetched.fetch)
                && short_failure
                && let Some(delay) = RETRY_DELAYS.get(*tries)
            {
                *tries += 1;
                hypixel.retrying.push((now + *delay, fetched.fetch));
                return None;
            }
            hypixel.background.remove(&fetched.fetch);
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

    pub fn already_asked(&self, fetch: &Fetch) -> bool {
        self.asked.contains(fetch)
    }

    // Soopy refused a request, and the wait that it named has not ended.
    pub fn soopy_throttled(&self, now: Instant) -> bool {
        self.soopy_paused_until.is_some_and(|until| now < until)
    }

    // The same for ninjune.dev, with the end of the wait.
    pub fn coleweight_throttled(&self, now: Instant) -> Option<Instant> {
        self.coleweight_paused_until.filter(|until| now < *until)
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
        mojang.paused_until.take_if(|until| now >= *until);
        while mojang.paused_until.is_none()
            && mojang.sent.len() < BURST
            && let Some(fetch) = mojang.held.pop_front().or_else(|| {
                let fetch = (mojang.sent.len() < BACKGROUND_BURST)
                    .then(|| mojang.next_in_background())
                    .flatten()?;
                mojang.sent_in_background.insert(fetch.clone());
                Some(fetch)
            })
        {
            mojang.sent.push_back(now);
            fetches.push(fetch);
        }
        let hypixel = &mut self.hypixel;
        for (_, fetch) in hypixel.retrying.extract_if(.., |(at, _)| *at <= now) {
            hypixel.held.push_front(fetch);
        }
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

    pub(super) fn fetch_hypixel_in_background(
        &mut self,
        fetch: Fetch,
        now: Instant,
    ) -> Vec<Action> {
        let fetches = self.fetches.ask_hypixel_in_background(fetch, now);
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
        let body = fetched.body();
        let mut actions = match fetched.fetch {
            Fetch::UuidOfName(_) | Fetch::UuidsOfNames(_) | Fetch::NameOfUuid(_) => {
                self.directory_fetched(fetched, now)
            }
            Fetch::Profiles(_)
            | Fetch::Player(_)
            | Fetch::OnlineStatus(_)
            | Fetch::KeyCheck
            | Fetch::Guild(_) => {
                let outcomes = self.lookups.fetched(fetched, now);
                self.hypixel_outcomes(outcomes, now)
            }
            Fetch::HypixelStatus => self.status_fetched(body, Listed::Incident),
            Fetch::HypixelMaintenance => self.status_fetched(body, Listed::Maintenance),
            Fetch::SkyBlockVersion => self.version_fetched(body, now),
            Fetch::Election => self.election_fetched(body, now),
            Fetch::Soopy { .. } => self.soopy_fetched(fetched),
            Fetch::ItemNames => self.item_names_fetched(body, now),
            Fetch::Bazaar => self.bazaar_fetched(body, now),
            Fetch::LowestBins => self.lowest_bins_fetched(body, now),
            Fetch::BestiaryFamilies => self.list_fetched::<Bestiary>(body, now),
            Fetch::Collections => self.list_fetched::<Collections>(body, now),
            Fetch::Coleweight(uuid) => self.coleweight_fetched(uuid, body, now),
            Fetch::ColeweightLeaderboard => self.leaderboard_fetched(body, now),
            Fetch::ColeweightCosts => self.coleweight_costs_fetched(body),
        };
        actions.extend(self.fetch_tick(now));
        actions
    }
}
