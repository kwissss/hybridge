use std::cmp::Reverse;
use std::collections::HashMap;
use std::time::{Duration, Instant};

use serde_json::Value;

use super::commands::prices::price_answer;
use super::fetch_queue::{Fetched, unavailable};
use super::item_names;
use super::item_search::{Match, Words, best};
use super::{Action, Core, Fetch, Requester};

const PRICES_COUNT: Duration = Duration::from_secs(60);
const NAMES_COUNT: Duration = Duration::from_secs(86_400);
// After a failed read, the table is not asked for again in this time.
const PAUSE: Duration = Duration::from_secs(60);
// Far above every price in the game, so that the sums of an answer cannot overflow.
const HIGHEST_PRICE: f64 = 1e15;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Market {
    Bazaar,
    Auctions,
}

impl Market {
    fn fetch(self) -> Fetch {
        match self {
            Market::Bazaar => Fetch::Bazaar,
            Market::Auctions => Fetch::LowestBins,
        }
    }

    fn other(self) -> Market {
        match self {
            Market::Bazaar => Market::Auctions,
            Market::Auctions => Market::Bazaar,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Price {
    // What an instant buy costs and what an instant sale gives, or None without an order.
    Bazaar { buy: Option<f64>, sell: Option<f64> },
    LowestBin(f64),
}

// What the tables say about the item that a member typed.
#[derive(Debug, PartialEq)]
pub(super) enum Found {
    Price(String, Price),
    // Only the other market can have the item.
    Elsewhere(String),
    // An item that no market has at the moment.
    Nowhere(String),
    NoItem,
    // Not in this market, and the table of the other one, which could name it, cannot be read.
    OnlyNotHere,
    // A table that the answer needs cannot be read.
    Unavailable(String),
}

struct Entry {
    name: String,
    words: Words,
}

impl Entry {
    fn new(name: String) -> Self {
        Self {
            words: Words::of(&name),
            name,
        }
    }
}

// A table as its last good read left it.
struct Table<T> {
    read: Option<(Instant, T)>,
    failed_at: Option<Instant>,
}

impl<T> Default for Table<T> {
    fn default() -> Self {
        Self {
            read: None,
            failed_at: None,
        }
    }
}

enum State {
    Ready,
    Failed,
    Missing,
}

impl<T> Table<T> {
    fn state(&self, counts: Duration, now: Instant) -> State {
        let within = |at: Instant, time| now.duration_since(at) < time;
        if (self.read.as_ref()).is_some_and(|(at, _)| within(*at, counts)) {
            State::Ready
        } else if self.failed_at.is_some_and(|at| within(at, PAUSE)) {
            State::Failed
        } else {
            State::Missing
        }
    }

    fn store(&mut self, table: Option<T>, now: Instant) {
        match table {
            Some(table) => {
                self.read = Some((now, table));
                self.failed_at = None;
            }
            None => self.failed_at = Some(now),
        }
    }

    fn table(&self) -> Option<&T> {
        self.read.as_ref().map(|(_, table)| table)
    }
}

// The names of Hypixel's list by ID, and each item of it in the order of the alphabet.
struct Items {
    names: HashMap<String, String>,
    entries: Vec<Entry>,
}

// The ID and the price of each item in a price table.
type Rows = Vec<(String, Price)>;

struct Question {
    requester: Requester,
    market: Market,
    item: Words,
}

#[derive(Default)]
pub(super) struct MarketPrices {
    items: Table<Items>,
    bazaar: Table<Rows>,
    auctions: Table<Rows>,
    // The rows of both tables with their names. Of two that match a text equally well, the first
    // one counts: the one with more trade on the bazaar, and the one that comes first in the
    // alphabet on the auction house.
    bazaar_entries: Vec<(Entry, Price)>,
    auction_entries: Vec<(Entry, Price)>,
    waiting: Vec<Question>,
}

impl MarketPrices {
    // Err holds the tables that are still needed.
    fn find(
        &self,
        market: Market,
        item: &Words,
        auctions_on: bool,
        now: Instant,
    ) -> Result<Found, Vec<Fetch>> {
        // The names change rarely, so the old ones still count while Hypixel gives no new ones.
        let items = self.items.state(NAMES_COUNT, now);
        let own = self.state(market, now);
        let missing: Vec<Fetch> = [(&items, Fetch::ItemNames), (&own, market.fetch())]
            .into_iter()
            .filter(|(state, _)| matches!(state, State::Missing))
            .map(|(_, fetch)| fetch)
            .collect();
        if !missing.is_empty() {
            return Err(missing);
        }
        if matches!(own, State::Failed) {
            return Ok(Found::Unavailable(unavailable(&market.fetch())));
        }
        let Some(items) = self.items.table() else {
            return Ok(Found::Unavailable(unavailable(&Fetch::ItemNames)));
        };
        let in_items = |how| {
            let words = items.entries.iter().map(|entry| &entry.words);
            best(item, words, how).map(|at| items.entries[at].name.clone())
        };
        let in_own = |how| self.price(market, item, how);
        let price =
            |(entry, price): &(Entry, Price)| Found::Price(entry.name.clone(), price.clone());

        if let Some(found) = in_own(Match::Exact) {
            return Ok(price(found));
        }
        let exact_item = in_items(Match::Exact);
        if market == Market::Bazaar
            && let Some(name) = exact_item
        {
            return Ok(Found::Elsewhere(name));
        }
        if exact_item.is_none()
            && let Some(found) = in_own(Match::Words)
        {
            return Ok(price(found));
        }

        let other = market.other();
        let other_on = other == Market::Bazaar || auctions_on;
        let other_state = self.state(other, now);
        if other_on && matches!(other_state, State::Missing) {
            return Err(vec![other.fetch()]);
        }
        let no_match = if other_on && matches!(other_state, State::Failed) {
            Found::OnlyNotHere
        } else {
            Found::NoItem
        };
        let in_other = |how| {
            (other_on && matches!(other_state, State::Ready))
                .then(|| self.price(other, item, how))
                .flatten()
                .map(|(entry, _)| Found::Elsewhere(entry.name.clone()))
        };
        let unsold = |name| match market {
            Market::Bazaar => Found::Elsewhere(name),
            Market::Auctions => Found::Nowhere(name),
        };
        Ok(in_other(Match::Exact)
            .or_else(|| exact_item.map(unsold))
            .or_else(|| in_other(Match::Words))
            .or_else(|| in_items(Match::Words).map(unsold))
            .or_else(|| in_own(Match::Typo).map(price))
            .or_else(|| in_other(Match::Typo))
            .or_else(|| in_items(Match::Typo).map(unsold))
            .unwrap_or(no_match))
    }

    fn state(&self, market: Market, now: Instant) -> State {
        match market {
            Market::Bazaar => self.bazaar.state(PRICES_COUNT, now),
            Market::Auctions => self.auctions.state(PRICES_COUNT, now),
        }
    }

    fn price(&self, market: Market, item: &Words, how: Match) -> Option<&(Entry, Price)> {
        let entries = match market {
            Market::Bazaar => &self.bazaar_entries,
            Market::Auctions => &self.auction_entries,
        };
        let words = entries.iter().map(|(entry, _)| &entry.words);
        best(item, words, how).map(|at| &entries[at])
    }

    fn store(&mut self, fetch: &Fetch, body: Option<&str>, now: Instant) {
        let rows = body
            .and_then(|body| serde_json::from_str::<Vec<Value>>(body).ok())
            .filter(|rows| !rows.is_empty());
        match fetch {
            Fetch::ItemNames => self.items.store(rows.map(|rows| items(&rows)), now),
            Fetch::Bazaar => self.bazaar.store(rows.map(|rows| bazaar_rows(&rows)), now),
            _ => self
                .auctions
                .store(rows.map(|rows| auction_rows(&rows)), now),
        }
        self.bazaar_entries = named(&self.bazaar, &self.items);
        self.auction_entries = named(&self.auctions, &self.items);
        self.auction_entries
            .sort_by(|(entry, _), (other, _)| entry.name.cmp(&other.name));
    }
}

fn named(rows: &Table<Rows>, items: &Table<Items>) -> Vec<(Entry, Price)> {
    let names = items.table().map(|items| &items.names);
    (rows.table().into_iter().flatten())
        .filter_map(|(id, price)| {
            let name = names.and_then(|names| names.get(id)).cloned();
            let name = name.or_else(|| item_names::from_id(id))?;
            Some((Entry::new(name), price.clone()))
        })
        .collect()
}

fn items(rows: &[Value]) -> Items {
    let names: HashMap<String, String> = rows
        .iter()
        .filter_map(|row| {
            let name = item_names::clean(row[1].as_str()?)?;
            Some((row[0].as_str()?.into(), name))
        })
        .collect();
    let mut sorted: Vec<&String> = names.values().collect();
    sorted.sort();
    sorted.dedup();
    let entries = sorted.into_iter().cloned().map(Entry::new).collect();
    Items { names, entries }
}

fn price(value: &Value) -> Option<f64> {
    let price = value.as_f64()?;
    (0.0..=HIGHEST_PRICE).contains(&price).then_some(price)
}

// The product with the most trade first.
fn bazaar_rows(rows: &[Value]) -> Rows {
    let mut products: Vec<(u64, String, Price)> = rows
        .iter()
        .filter_map(|row| {
            let prices = Price::Bazaar {
                buy: price(&row[1]),
                sell: price(&row[2]),
            };
            Some((
                row[3].as_u64().unwrap_or(0),
                row[0].as_str()?.into(),
                prices,
            ))
        })
        .collect();
    products.sort_by_key(|(trade, ..)| Reverse(*trade));
    (products.into_iter())
        .map(|(_, id, prices)| (id, prices))
        .collect()
}

// The cheapest item first, so that of two items with the same name the cheaper one counts.
fn auction_rows(rows: &[Value]) -> Rows {
    let mut bins: Vec<(f64, String)> = rows
        .iter()
        .filter_map(|row| Some((price(&row[1])?, row[0].as_str()?.into())))
        .collect();
    bins.sort_by(|(one, _), (other, _)| one.total_cmp(other));
    (bins.into_iter())
        .map(|(price, id)| (id, Price::LowestBin(price)))
        .collect()
}

impl Core {
    pub(super) fn ask_price(
        &mut self,
        requester: Requester,
        market: Market,
        item: &str,
        now: Instant,
    ) -> Vec<Action> {
        let item = Words::typed(item);
        let question = Question {
            requester,
            market,
            item,
        };
        self.price_step(question, now)
    }

    // Answers the question, or asks for the tables that it still needs.
    fn price_step(&mut self, question: Question, now: Instant) -> Vec<Action> {
        let Question {
            requester,
            market,
            item,
        } = question;
        let auctions_on = self.settings.auction_prices();
        match self.market_prices.find(market, &item, auctions_on, now) {
            Ok(found) => {
                let answer = price_answer(market, &found, &self.settings);
                self.answer(requester, answer, now)
            }
            Err(missing) => {
                let (wait, requester) = requester.waits(false);
                self.market_prices.waiting.push(Question {
                    requester,
                    market,
                    item,
                });
                let mut actions: Vec<Action> = wait.into_iter().collect();
                for fetch in missing {
                    actions.extend(self.fetch(fetch, now));
                }
                actions
            }
        }
    }

    pub(super) fn prices_fetched(&mut self, fetched: Fetched, now: Instant) -> Vec<Action> {
        let body = match &fetched.result {
            Ok(response) if response.status == 200 => Some(response.body.as_str()),
            _ => None,
        };
        self.market_prices.store(&fetched.fetch, body, now);
        let waiting = std::mem::take(&mut self.market_prices.waiting);
        (waiting.into_iter())
            .flat_map(|question| self.price_step(question, now))
            .collect()
    }
}
