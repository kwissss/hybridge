use std::collections::{HashMap, HashSet, VecDeque};
use std::time::{Duration, Instant};

use super::bestiary::Bestiary;
use super::collections::Collections;
use super::fetches::{ApiResponse, Fetch, Fetched, Source};
use super::hypixel_news::Listed;
use super::item_list::ItemList;
use super::lookups::KeyedFetch;
use super::{Action, ByKey, Core, HypixelKey, NetworthTable};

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
// A person who waits hears of a longer pause at once.
const SHORT_PAUSE: Duration = Duration::from_secs(10);
// A throttle of ninjune.dev without Retry-After stops the requests to it for this long.
const COLEWEIGHT_PAUSE: Duration = Duration::from_secs(60);
// A Hypixel fetch that nobody waits for goes again after a 5xx, a timeout, or a connection
// error, once after each of these waits.
const RETRY_DELAYS: [Duration; 3] = [
    Duration::from_secs(30),
    Duration::from_secs(120),
    Duration::from_secs(300),
];

// The requests to Mojang and Hypixel, each held until the rate policy of its API lets it go.
#[derive(Default)]
pub(super) struct FetchQueue {
    // From the ask until the answer counts, so a second ask for the same fetch adds nothing.
    asked: HashSet<Fetch>,
    // The asked fetches that something in the background needs too, also after a person asked for
    // the same one.
    asked_in_background: HashSet<Fetch>,
    mojang: Mojang,
    // Hypixel limits each key on its own.
    hypixel: ByKey<Hypixel>,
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
    in_flight: HashSet<Fetch>,
}

impl Hypixel {
    // A fetch in the background goes up once somebody waits for it, and a failure of it then
    // counts at once. Whether the fetch waited for another try, which now goes out.
    fn wanted_by_somebody(&mut self, fetch: &Fetch) -> bool {
        self.background.remove(fetch);
        let waits = self.retrying.iter().position(|(_, held)| held == fetch);
        waits.map(|at| self.retrying.remove(at)).is_some()
    }

    fn tick(&mut self, now: Instant) -> Vec<Fetch> {
        for (_, fetch) in self.retrying.extract_if(.., |(at, _)| *at <= now) {
            self.held.push_front(fetch);
        }
        if self.paused_until.take_if(|until| now >= *until).is_some() {
            self.remaining = None;
        }
        let mut fetches = Vec::new();
        // Fetches already in flight count against the limit, so a new one waits while
        // Hypixel allows no more requests than are on the way.
        while self.paused_until.is_none()
            && (self.remaining).is_none_or(|remaining| remaining as usize > self.in_flight.len())
            && let Some(fetch) = self.held.pop_front()
        {
            self.in_flight.insert(fetch.clone());
            fetches.push(fetch);
        }
        fetches
    }
}

fn long_rest(paused_until: Option<Instant>, now: Instant) -> Option<Duration> {
    let rest = paused_until?.saturating_duration_since(now);
    (rest > SHORT_PAUSE).then_some(rest)
}

impl FetchQueue {
    // For a fetch that carries no key.
    pub fn ask(&mut self, fetch: Fetch, now: Instant) -> Vec<Action> {
        if !self.asked.insert(fetch.clone()) {
            // As with a Hypixel fetch in the background.
            self.mojang.sent_in_background.remove(&fetch);
            let background = &mut self.mojang.background;
            let Some(at) = background.iter().position(|held| *held == fetch) else {
                return vec![];
            };
            background.remove(at);
        }
        if fetch.source() != Source::Mojang {
            return vec![Action::Fetch(fetch)];
        }
        self.mojang.held.push_back(fetch);
        self.tick(now)
    }

    // For a source that fails its reads while it throttles the bridge. None when the pause keeps the
    // fetch back. A fetch that is on its way already still gets its answer, also during a pause.
    pub fn ask_unless_paused(&mut self, fetch: Fetch, now: Instant) -> Option<Vec<Action>> {
        if !self.asked.contains(&fetch) && self.coleweight_throttled(now).is_some() {
            return None;
        }
        Some(self.ask(fetch, now))
    }

    // A fetch that already waits or is on its way keeps its key.
    pub fn ask_hypixel(&mut self, fetch: KeyedFetch, now: Instant) -> Vec<Action> {
        let (fetch, mut key) = fetch.into_parts();
        if !self.asked.insert(fetch.clone()) {
            let waits = (HypixelKey::ALL.into_iter())
                .find(|key| self.hypixel.of_mut(*key).wanted_by_somebody(&fetch));
            match waits {
                Some(kept) => key = kept,
                None => return vec![],
            }
        }
        self.hypixel.of_mut(key).held.push_back(fetch);
        self.tick(now)
    }

    // Only for a Mojang lookup. It goes out at the next tick, with the names asked before it.
    pub fn ask_in_background(&mut self, fetch: Fetch) {
        self.asked_in_background.insert(fetch.clone());
        if self.asked.insert(fetch.clone()) {
            self.mojang.background.push_back(fetch);
        }
    }

    // Only for a Hypixel fetch that nobody waits for. It goes again after a short failure.
    pub fn ask_hypixel_in_background(&mut self, fetch: KeyedFetch, now: Instant) -> Vec<Action> {
        let (fetch, key) = fetch.into_parts();
        self.asked_in_background.insert(fetch.clone());
        if !self.asked.insert(fetch.clone()) {
            return vec![];
        }
        let hypixel = self.hypixel.of_mut(key);
        hypixel.background.insert(fetch.clone(), 0);
        hypixel.held.push_back(fetch);
        self.tick(now)
    }

    // The key that a Hypixel fetch on its way carries.
    pub fn key_of(&self, fetch: &Fetch) -> HypixelKey {
        if self.hypixel.guild.in_flight.contains(fetch) {
            HypixelKey::Guild
        } else {
            HypixelKey::Application
        }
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
                let until = (response.retry_after)
                    .and_then(|wait| now.checked_add(wait))
                    .unwrap_or(now + MOJANG_PAUSE);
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
        if fetched.fetch.source() == Source::Coleweight
            && let Ok(response) = &fetched.result
            && response.status == 429
        {
            // A wait past the end of the clock counts as none.
            let until = (response.retry_after)
                .and_then(|wait| now.checked_add(wait))
                .unwrap_or(now + COLEWEIGHT_PAUSE);
            self.coleweight_paused_until = self.coleweight_paused_until.max(Some(until));
        }
        if fetched.fetch.source() == Source::Hypixel {
            let key = self.key_of(&fetched.fetch);
            let hypixel = self.hypixel.of_mut(key);
            hypixel.in_flight.remove(&fetched.fetch);
            if let Ok(ApiResponse {
                rate_limit: Some(limit),
                ..
            }) = &fetched.result
            {
                hypixel.remaining = Some(limit.remaining);
                if limit.remaining == 0 {
                    let reset = now.checked_add(limit.reset);
                    hypixel.paused_until = reset.or(Some(now + THROTTLE_PAUSE));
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
                    self.forget(&Fetch::UuidOfName(name.clone()));
                }
            }
            fetch => self.forget(fetch),
        }
        Some(fetched)
    }

    fn forget(&mut self, fetch: &Fetch) {
        self.asked.remove(fetch);
        self.asked_in_background.remove(fetch);
    }

    // The fetches that a long pause holds back, each with the rest of the pause. A batch gives each
    // of its names.
    pub fn held_back(&self, now: Instant) -> Vec<(Fetch, Duration)> {
        let mojang = &self.mojang;
        let mut held = Vec::new();
        if let Some(rest) = long_rest(mojang.paused_until, now) {
            for fetch in mojang.held.iter().chain(&mojang.background) {
                match fetch {
                    Fetch::UuidsOfNames(names) => held
                        .extend((names.iter()).map(|name| (Fetch::UuidOfName(name.clone()), rest))),
                    fetch => held.push((fetch.clone(), rest)),
                }
            }
        }
        for key in HypixelKey::ALL {
            if let Some(rest) = self.long_pause(key, now) {
                let fetches = &self.hypixel.of(key).held;
                held.extend(fetches.iter().map(|fetch| (fetch.clone(), rest)));
            }
        }
        held
    }

    pub fn long_pause(&self, key: HypixelKey, now: Instant) -> Option<Duration> {
        long_rest(self.hypixel.of(key).paused_until, now)
    }

    // The people behind a fetch that is held back got their answer. Unless somebody else waits for
    // it, the fetch goes back among the ones in the background, or away when nothing there needs it.
    pub fn people_left(&mut self, fetch: &Fetch, somebody_waits: bool) {
        if somebody_waits {
            return;
        }
        let in_background = self.asked_in_background.contains(fetch);
        let mojang = &mut self.mojang;
        if let Some(at) = mojang.held.iter().position(|held| held == fetch) {
            mojang.held.remove(at);
            if in_background {
                mojang.background.push_back(fetch.clone());
            } else {
                self.forget(fetch);
            }
            return;
        }
        for key in HypixelKey::ALL {
            let hypixel = self.hypixel.of_mut(key);
            let Some(at) = hypixel.held.iter().position(|held| held == fetch) else {
                continue;
            };
            if in_background {
                hypixel.background.insert(fetch.clone(), 0);
            } else {
                hypixel.held.remove(at);
                self.forget(fetch);
            }
            return;
        }
    }

    pub fn already_asked(&self, fetch: &Fetch) -> bool {
        self.asked.contains(fetch)
    }

    // The end of the wait that ninjune.dev named when it refused a request, until it is over.
    pub fn coleweight_throttled(&self, now: Instant) -> Option<Instant> {
        self.coleweight_paused_until.filter(|until| now < *until)
    }

    pub fn tick(&mut self, now: Instant) -> Vec<Action> {
        let mojang = &mut self.mojang;
        while mojang
            .sent
            .front()
            .is_some_and(|at| now.duration_since(*at) >= WINDOW)
        {
            mojang.sent.pop_front();
        }
        let mut actions = Vec::new();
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
            actions.push(Action::Fetch(fetch));
        }
        for key in HypixelKey::ALL {
            let fetches = self.hypixel.of_mut(key).tick(now);
            actions.extend(fetches.into_iter().map(|fetch| key.sends(fetch)));
        }
        actions
    }
}

impl Core {
    // For a fetch that carries no key. The compiler does not refuse one that needs a key here, and
    // its log line then has the cause "missing". A fetch for ninjune.dev goes through
    // `fetch_unless_paused`.
    pub(super) fn fetch(&mut self, fetch: Fetch, now: Instant) -> Vec<Action> {
        debug_assert!(
            fetch.source() != Source::Coleweight,
            "{} can be refused during a pause",
            fetch.name()
        );
        self.fetches.ask(fetch, now)
    }

    // For a fetch for ninjune.dev. None while its throttle keeps the fetch back, so no answer comes.
    pub(super) fn fetch_unless_paused(
        &mut self,
        fetch: Fetch,
        now: Instant,
    ) -> Option<Vec<Action>> {
        self.fetches.ask_unless_paused(fetch, now)
    }

    pub(super) fn fetch_hypixel(&mut self, fetch: KeyedFetch, now: Instant) -> Vec<Action> {
        self.fetches.ask_hypixel(fetch, now)
    }

    pub(super) fn fetch_in_background(&mut self, fetch: Fetch) {
        self.fetches.ask_in_background(fetch);
    }

    pub(super) fn fetch_hypixel_in_background(
        &mut self,
        fetch: KeyedFetch,
        now: Instant,
    ) -> Vec<Action> {
        self.fetches.ask_hypixel_in_background(fetch, now)
    }

    pub(super) fn fetch_tick(&mut self, now: Instant) -> Vec<Action> {
        self.fetches.tick(now)
    }

    pub(super) fn fetched(&mut self, fetched: Fetched, now: Instant) -> Vec<Action> {
        let key = self.fetches.key_of(&fetched.fetch);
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
            | Fetch::Museum(_)
            | Fetch::Garden(_)
            | Fetch::Bingo(_)
            | Fetch::KeyCheck
            | Fetch::GuildKeyCheck
            | Fetch::Guild(_)
            | Fetch::GuildOf(_)
            | Fetch::GuildByName(_) => {
                let outcomes = self.lookups.fetched(fetched, key, now);
                self.hypixel_outcomes(outcomes, now)
            }
            Fetch::HypixelStatus => self.status_fetched(body, Listed::Incident),
            Fetch::HypixelMaintenance => self.status_fetched(body, Listed::Maintenance),
            Fetch::SkyBlockVersion => self.version_fetched(body, now),
            Fetch::Election => self.election_fetched(body, now),
            Fetch::FireSales => self.fire_sales_fetched(body, now),
            Fetch::BingoEvent => self.bingo_event_fetched(body, now),
            Fetch::ItemNames => {
                let mut actions = self.list_fetched::<ItemList>(body, now);
                actions.extend(self.prices_stored(now));
                actions
            }
            Fetch::Bazaar => self.bazaar_fetched(body, now),
            Fetch::LowestBins => self.lowest_bins_fetched(body, now),
            Fetch::NetworthPrices => {
                self.networth_table(NetworthTable::Prices, body.is_some(), now)
            }
            Fetch::NetworthItems => self.networth_table(NetworthTable::Items, body.is_some(), now),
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
