use std::collections::HashMap;
use std::time::{Duration, Instant, SystemTime};

use serde_json::Value;

use super::cached::{Cached, State};
use super::commands::networth::{Coins, NETWORTH, networth_answer};
use super::commands::skyblock::api_off;
use super::directory::Player;
use super::fetches::unavailable;
use super::lookup_answers::{failure, needed};
use super::lookups::{Asking, Question, Read};
use super::market_prices::NAMES_COUNT;
use super::player_api::Profile;
use super::{Action, Cause, CommandAnswer, Core, Fetch, PlayerUuid, ProfileId, Requester};

const PRICES_COUNT: Duration = Duration::from_secs(300);
// Any member can cause a read, so a failed one stops the next one for this long.
const MUSEUM_PAUSE: Duration = Duration::from_secs(60);

// The two tables that a total needs. The API adapter gives them to the engine, because the core
// uses nothing of them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NetworthTable {
    Prices,
    Items,
}

// What the engine needs of a player, as Hypixel's answers hold it.
#[derive(Debug, Clone, PartialEq)]
pub struct NetworthQuestion {
    pub member: Value,
    pub museum: Option<Value>,
    pub bank: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NetworthFailure {
    // An item is no NBT data.
    Undecodable,
    Other,
}

pub(super) enum Museum {
    Shown(Value),
    // Or never used.
    Hidden,
    NotAvailable,
}

// A member who asks, with the player's name as Mojang writes it.
type AskedBy = (Requester, String);

// A command that waits for the profile.
struct ProfileAsk {
    asked_by: AskedBy,
    cause: Cause,
}

// One player, whose total goes to everyone who asks before it is there.
struct Pending {
    player: PlayerUuid,
    asked_by: Vec<AskedBy>,
    profile: String,
    profile_id: Option<ProfileId>,
    coins: Coins,
    // The time of the older of the two answers, the profile and the museum.
    read_at: Instant,
    // The engine takes it.
    member: Value,
    // None until it is known. The engine takes the value of a shown one.
    museum: Option<Museum>,
    calculating: bool,
}

#[derive(Default)]
pub(super) struct Networths {
    // The engine holds the tables, and here is only how old they are.
    prices: Cached<()>,
    items: Cached<()>,
    asking: Asking<ProfileAsk>,
    pending: Vec<Pending>,
    failed_museums: HashMap<ProfileId, Instant>,
}

impl Core {
    pub(super) fn networth_of(
        &mut self,
        requester: Requester,
        Player { uuid, name }: Player,
        cause: Cause,
        now: Instant,
    ) -> Vec<Action> {
        let ask = ProfileAsk {
            asked_by: (requester, name.plain().to_string()),
            cause: cause.clone(),
        };
        self.networths.asking.push(uuid, ask);
        self.ask_hypixel(Question::Profile(uuid), cause, now)
    }

    pub(super) fn networth_profile(
        &mut self,
        uuid: PlayerUuid,
        read: &Result<Read<Option<Profile>>, String>,
        now: Instant,
    ) -> Vec<Action> {
        let asks = self.networths.asking.collect(uuid);
        let Some(cause) = asks.first().map(|ask| ask.cause.clone()) else {
            return vec![];
        };
        let mut asked_by: Vec<AskedBy> = asks.into_iter().map(|ask| ask.asked_by).collect();
        let player = &asked_by[0].1;
        let found = needed(read, player).and_then(|found| {
            if found.member["inventory"]["inv_contents"].is_null() {
                return Err(api_off("Inventory", player, &found.name));
            }
            Ok(found)
        });
        let read_at = read.as_ref().map_or(now, |read| read.at);
        let found = match found {
            Ok(found) => found,
            Err(text) => {
                let at = self.old_read(read_at, now);
                return self.networth_failure(asked_by, &text, at);
            }
        };
        if let Some(pending) = (self.networths.pending.iter_mut()).find(|one| one.player == uuid) {
            pending.asked_by.append(&mut asked_by);
            return vec![];
        }
        self.networths.pending.push(Pending {
            player: uuid,
            asked_by,
            profile: found.name.clone(),
            profile_id: found.id,
            coins: Coins::of(found),
            read_at,
            member: found.member.clone(),
            museum: None,
            calculating: false,
        });
        // Without prices, the museum is not asked for.
        let mut actions = self.networth_step(now);
        let waits = |one: &&mut Pending| one.player == uuid;
        let Some(pending) = self.networths.pending.iter_mut().find(waits) else {
            return actions;
        };
        let readable = pending.profile_id.filter(|id| {
            let failed_at = self.networths.failed_museums.get(id);
            failed_at.is_none_or(|at| now.duration_since(*at) >= MUSEUM_PAUSE)
        });
        actions.extend(match readable {
            Some(id) => self.ask_hypixel(Question::Museum(uuid, id), cause, now),
            None => {
                pending.museum = Some(Museum::NotAvailable);
                self.networth_step(now)
            }
        });
        actions
    }

    pub(super) fn museum_read(
        &mut self,
        uuid: PlayerUuid,
        museum: Result<Read<Option<Value>>, String>,
        now: Instant,
    ) -> Vec<Action> {
        let networths = &mut self.networths;
        let Some(pending) = (networths.pending.iter_mut()).find(|one| one.player == uuid) else {
            return vec![];
        };
        if museum.is_err()
            && let Some(id) = pending.profile_id
        {
            networths
                .failed_museums
                .retain(|_, at| now.duration_since(*at) < MUSEUM_PAUSE);
            networths.failed_museums.insert(id, now);
        }
        if let Ok(read) = &museum {
            pending.read_at = pending.read_at.min(read.at);
        }
        pending.museum = Some(match museum.map(|read| read.found) {
            Ok(Some(museum)) => Museum::Shown(museum),
            Ok(None) => Museum::Hidden,
            Err(_) => Museum::NotAvailable,
        });
        self.networth_step(now)
    }

    pub(super) fn networth_table(
        &mut self,
        table: NetworthTable,
        loaded: bool,
        now: Instant,
    ) -> Vec<Action> {
        let kept = match table {
            NetworthTable::Prices => &mut self.networths.prices,
            NetworthTable::Items => &mut self.networths.items,
        };
        kept.store(loaded.then_some(()), now);
        self.networth_step(now)
    }

    // Asks for the tables that are missing or too old, or sends each player whose data is there to
    // the engine.
    fn networth_step(&mut self, now: Instant) -> Vec<Action> {
        let networths = &mut self.networths;
        if networths.pending.iter().all(|one| one.calculating) {
            return vec![];
        }
        let prices = networths.prices.state(PRICES_COUNT, now);
        // The items change rarely, so the old ones still count while Hypixel gives no new ones.
        let items = match networths.items.state(NAMES_COUNT, now) {
            State::Failed if networths.items.value().is_some() => State::Ready,
            state => state,
        };
        let tables = [
            (Fetch::NetworthPrices, prices),
            (Fetch::NetworthItems, items),
        ];
        if let Some((fetch, _)) = tables.iter().find(|(_, state)| *state == State::Failed) {
            let text = unavailable(fetch);
            let waiting: Vec<Pending> = (networths.pending)
                .extract_if(.., |one| !one.calculating)
                .collect();
            return (waiting.into_iter())
                .flat_map(|one| self.networth_failure(one.asked_by, &text, None))
                .collect();
        }
        let missing: Vec<Fetch> = (tables.into_iter())
            .filter(|(_, state)| *state == State::Missing)
            .map(|(fetch, _)| fetch)
            .collect();
        if !missing.is_empty() {
            return (missing.into_iter())
                .flat_map(|fetch| self.fetch(fetch, now))
                .collect();
        }
        let ready = (networths.pending.iter_mut()).filter(|one| !one.calculating);
        ready
            .filter_map(|one| {
                let museum = match one.museum.as_mut()? {
                    Museum::Shown(museum) => Some(museum.take()),
                    Museum::Hidden | Museum::NotAvailable => None,
                };
                one.calculating = true;
                Some(Action::CalculateNetworth {
                    player: one.player,
                    question: Box::new(NetworthQuestion {
                        member: one.member.take(),
                        museum,
                        bank: one.coins.bank.unwrap_or(0),
                    }),
                })
            })
            .collect()
    }

    pub(super) fn networth_calculated(
        &mut self,
        player: PlayerUuid,
        total: Result<f64, NetworthFailure>,
        now: Instant,
    ) -> Vec<Action> {
        let calculated = (self.networths.pending)
            .extract_if(.., |one| one.calculating && one.player == player)
            .next();
        let Some(Pending {
            asked_by,
            profile,
            coins,
            museum,
            read_at,
            ..
        }) = calculated
        else {
            return vec![];
        };
        let at = self.old_read(read_at, now);
        (asked_by.into_iter())
            .flat_map(|(requester, name)| {
                let answer = match total {
                    Ok(total) => {
                        let line = networth_answer(&name, &profile, &coins, museum.as_ref(), total);
                        CommandAnswer::in_game(line).read_at(at)
                    }
                    Err(NetworthFailure::Undecodable) => {
                        let text = format!(
                            "{name} ({profile}) has an item that Hybridge can't read, so the \
                             networth is not known."
                        );
                        failure(&NETWORTH, text).read_at(at)
                    }
                    Err(NetworthFailure::Other) => failure(
                        &NETWORTH,
                        format!("The networth of {name} could not be calculated. Try again later."),
                    ),
                };
                self.answer(requester, answer)
            })
            .collect()
    }

    // Without a time when the text says nothing about what Hypixel answered, or the data is fresh.
    fn networth_failure(
        &mut self,
        asked_by: Vec<AskedBy>,
        text: &str,
        at: Option<SystemTime>,
    ) -> Vec<Action> {
        (asked_by.into_iter())
            .flat_map(|(requester, _)| {
                let answer = failure(&NETWORTH, text.into()).read_at(at);
                self.answer(requester, answer)
            })
            .collect()
    }
}
