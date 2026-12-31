use std::time::{Duration, Instant};

use serde_json::Value;

use super::answer_style::shortened;
use super::asking::Asking;
use super::cached::{Cached, State};
use super::commands::networth::{NETWORTH, networth_answer};
use super::commands::purse::coins;
use super::commands::skyblock::api_off;
use super::data_ages::{DataAge, DataTime, or_old};
use super::directory::Player;
use super::fetches::unavailable;
use super::gains::{Count, NumbersNow, Records};
use super::lookup_answers::{asked_profile, failure, line_with_gains, needed};
use super::player_api::{ActiveProfiles, Profile, Profiles, profiles_of};
use super::questions::{PlayerRead, Question};
use super::{
    Action, Cause, Core, Fetch, NetworthTotal, PlayerHistoryEntry, PlayerUuid, ProfileId, Requester,
};

const PRICES_COUNT: Duration = Duration::from_secs(300);
const ITEMS_COUNT: Duration = Duration::from_secs(86_400);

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

// In coins.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CalculatedNetworth {
    pub total: f64,
    // None when only this calculation failed.
    pub without_cosmetics: Option<f64>,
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
    // Its name, or None for the selected one.
    profile: Option<&'static str>,
    cause: Cause,
}

// One profile of a player, whose total goes to everyone who asks before it is there.
struct Pending {
    player: PlayerUuid,
    asked_by: Vec<AskedBy>,
    profile: String,
    profile_id: Option<ProfileId>,
    // The purse, the bank, and the personal bank.
    coins: [Option<u64>; 3],
    // The time of the profile.
    read_at: DataTime,
    // None without an answer about the museum.
    museum_at: Option<DataTime>,
    // The engine takes it.
    member: Value,
    // None until it is known. The engine takes the value of a shown one.
    museum: Option<Museum>,
    calculating: bool,
}

pub(super) struct Networths {
    // The engine holds the tables, and here is only how old they are.
    prices: Cached<()>,
    items: Cached<()>,
    asking: Asking<ProfileAsk>,
    pending: Vec<Pending>,
}

impl Default for Networths {
    fn default() -> Self {
        Self {
            prices: Cached::fresh_only(PRICES_COUNT),
            // The items change rarely.
            items: Cached::old_after_failure(ITEMS_COUNT),
            asking: Asking::default(),
            pending: Vec::new(),
        }
    }
}

impl Networths {
    fn of_profile(&mut self, player: PlayerUuid, profile: &str) -> Option<&mut Pending> {
        (self.pending.iter_mut()).find(|one| one.player == player && one.profile == profile)
    }
}

impl Core {
    pub(super) fn networth_of(
        &mut self,
        requester: Requester,
        Player { uuid, name }: Player,
        profile: Option<&'static str>,
        cause: Cause,
        now: Instant,
    ) -> Vec<Action> {
        let ask = ProfileAsk {
            asked_by: (requester, name.plain().to_string()),
            profile,
            cause: cause.clone(),
        };
        self.networths.asking.push(uuid, ask);
        self.ask_hypixel(Question::Profile(uuid), cause, now)
    }

    pub(super) fn networth_profile(
        &mut self,
        uuid: PlayerUuid,
        read: &PlayerRead<Option<ActiveProfiles>>,
        now: Instant,
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        for ask in self.networths.asking.collect(uuid) {
            let player = &ask.asked_by.1;
            let data = or_old(read);
            let found = needed(data.map(|(found, _)| found), player)
                .and_then(|active| asked_profile(active, player, ask.profile))
                .and_then(|found| {
                    if found.member["inventory"]["inv_contents"].is_null() {
                        return Err(api_off("Inventory", player, &found.name));
                    }
                    Ok(found)
                });
            let read_at = data.map_or(now.into(), |(_, time)| time);
            actions.extend(match found {
                Ok(found) => self.start_networth(uuid, ask, found, read_at, now),
                Err(text) => {
                    let age = self.data_age(read_at, now);
                    self.networth_failure(vec![ask.asked_by], &text, age)
                }
            });
        }
        actions
    }

    fn start_networth(
        &mut self,
        uuid: PlayerUuid,
        ask: ProfileAsk,
        found: &Profile,
        read_at: DataTime,
        now: Instant,
    ) -> Vec<Action> {
        if let Some(pending) = self.networths.of_profile(uuid, &found.name) {
            pending.asked_by.push(ask.asked_by);
            return vec![];
        }
        self.networths.pending.push(Pending {
            player: uuid,
            asked_by: vec![ask.asked_by],
            profile: found.name.clone(),
            profile_id: found.id,
            coins: coins(&found.member, found.bank),
            read_at,
            museum_at: None,
            member: found.member.clone(),
            museum: None,
            calculating: false,
        });
        // Without prices, the museum is not asked for.
        let mut actions = self.networth_step(now);
        let Some(pending) = self.networths.of_profile(uuid, &found.name) else {
            return actions;
        };
        actions.extend(match found.id {
            Some(id) => self.ask_hypixel(Question::Museum(uuid, id), ask.cause, now),
            None => {
                pending.museum = Some(Museum::NotAvailable);
                self.networth_step(now)
            }
        });
        actions
    }

    pub(super) fn networth_museum(
        &mut self,
        uuid: PlayerUuid,
        profile: ProfileId,
        museum: PlayerRead<Option<Value>>,
        now: Instant,
    ) -> Vec<Action> {
        let Some(pending) = (self.networths.pending.iter_mut())
            // A read for !museum can come after the networth has its museum.
            .find(|one| {
                one.player == uuid && one.profile_id == Some(profile) && one.museum.is_none()
            })
        else {
            return vec![];
        };
        pending.museum_at = or_old(&museum).ok().map(|(_, time)| time);
        let museum = museum.or_else(|failed| failed.old.ok_or(()));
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
        let tables = [
            (Fetch::NetworthPrices, networths.prices.state(now)),
            (Fetch::NetworthItems, networths.items.state(now)),
        ];
        if let Some((fetch, _)) = tables
            .iter()
            .find(|(_, state)| matches!(state, State::Failed))
        {
            let text = unavailable(fetch);
            let waiting: Vec<Pending> = (networths.pending)
                .extract_if(.., |one| !one.calculating)
                .collect();
            return (waiting.into_iter())
                .flat_map(|one| self.networth_failure(one.asked_by, &text, None))
                .collect();
        }
        let missing: Vec<Fetch> = (tables.into_iter())
            .filter(|(_, state)| state.is_missing())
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
                    profile: one.profile.clone(),
                    question: Box::new(NetworthQuestion {
                        member: one.member.take(),
                        museum,
                        bank: one.coins[1].unwrap_or(0),
                    }),
                })
            })
            .collect()
    }

    pub(super) fn networth_calculated(
        &mut self,
        player: PlayerUuid,
        profile: &str,
        total: Result<CalculatedNetworth, NetworthFailure>,
        now: Instant,
    ) -> Vec<Action> {
        let calculated = (self.networths.pending)
            .extract_if(.., |one| {
                one.calculating && one.player == player && one.profile == profile
            })
            .next();
        let Some(Pending {
            asked_by,
            profile_id,
            coins: coins_now,
            museum,
            read_at,
            museum_at,
            ..
        }) = calculated
        else {
            return vec![];
        };
        // An unreadable item can't come from a museum that is hidden.
        let museum_counts = total.is_ok() || matches!(museum, Some(Museum::Shown(_)));
        let time = (museum_at.filter(|_| museum_counts)).map_or(read_at, |at| read_at.older(at));
        let age = self.data_age(time, now);
        let CalculatedNetworth {
            total,
            without_cosmetics,
        } = match total {
            Ok(calculated) => calculated,
            Err(failed) => return self.networth_unknown(asked_by, profile, failed, age),
        };
        let bank = coins_now[1].is_some();
        let with_museum = matches!(museum, Some(Museum::Shown(_)));
        let mut actions = Vec::new();
        if let (Some(profile), Some(at)) = (profile_id, time.new_read()) {
            actions.push(Action::KeepPlayerHistory(PlayerHistoryEntry::Networth(
                NetworthTotal {
                    player,
                    profile,
                    at: self.wall_time(at),
                    total,
                    bank,
                    museum: with_museum,
                },
            )));
        }
        let mut numbers = coins_now.to_vec();
        numbers.push(Some(total.round() as u64));
        let shown = NumbersNow {
            player,
            numbers,
            falls: true,
            records: profile_id.map(|profile| Records::Networth {
                player,
                profile,
                bank,
                museum: with_museum,
            }),
            read_at: read_at.at,
        };
        let earlier = move |record: &str| {
            let Profiles::Found(found) = profiles_of(record, player) else {
                return None;
            };
            let found = found.selected_or_first();
            Some(coins(&found.member, found.bank).into())
        };
        let profile = profile.to_string();
        let detail = without_cosmetics
            .map(|coins| format!("{} without cosmetics", shortened(coins.round() as u64)));
        actions.extend(
            self.with_earlier(shown, earlier, now, move |core, counts, _| {
                (asked_by.into_iter())
                    .flat_map(|(requester, name)| {
                        let line = |counts: &[Count]| {
                            Ok(networth_answer(
                                &name,
                                &profile,
                                coins_now,
                                museum.as_ref(),
                                counts,
                            ))
                        };
                        let mut answer = line_with_gains(counts, age, &core.settings, line)
                            .unwrap_or_else(|text| failure(&NETWORTH, text));
                        if let Some(detail) = &detail {
                            answer = answer.with_detail(detail);
                        }
                        core.answer(requester, answer.read_at(age))
                    })
                    .collect()
            }),
        );
        actions
    }

    fn networth_unknown(
        &mut self,
        asked_by: Vec<AskedBy>,
        profile: &str,
        failed: NetworthFailure,
        age: Option<DataAge>,
    ) -> Vec<Action> {
        (asked_by.into_iter())
            .flat_map(|(requester, name)| {
                let answer = match failed {
                    NetworthFailure::Undecodable => {
                        let text = format!(
                            "{name} ({profile}) has an item that Hybridge can't read, so the \
                             networth is not known."
                        );
                        failure(&NETWORTH, text).read_at(age)
                    }
                    NetworthFailure::Other => failure(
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
        age: Option<DataAge>,
    ) -> Vec<Action> {
        (asked_by.into_iter())
            .flat_map(|(requester, _)| {
                let answer = failure(&NETWORTH, text.into()).read_at(age);
                self.answer(requester, answer)
            })
            .collect()
    }
}
