use std::collections::HashMap;
use std::ops::{Range, RangeInclusive};
use std::time::{Duration, Instant, SystemTime};

use super::auto_ranks::DAY;
use super::cards::unix;
use super::coleweight::Coleweight;
use super::member_list::Membership;
use super::{Action, Core, Part, PlayerUuid};

// The store keeps the gains and the results of competitions for this long, so no competition takes
// longer.
pub const HISTORY_KEPT: Duration = Duration::from_secs(365 * 86_400);
pub(super) const WEEK: u32 = 7;
pub(super) const MONTH: u32 = 30;
// A player outside the guild keeps their history for this long.
const KEPT_OUTSIDE: Duration = Duration::from_secs(30 * 86_400);

// The highest weight of one profile, with the time of its last good read.
#[derive(Debug, Clone, PartialEq)]
pub struct ProfileWeight {
    pub uuid: PlayerUuid,
    // The name, which is all that the service gives.
    pub profile: String,
    pub weight: f64,
    pub at: SystemTime,
}

// What one round counted for a member, by the start of the round.
#[derive(Debug, Clone, PartialEq)]
pub struct ColeweightGain {
    pub uuid: PlayerUuid,
    pub at: SystemTime,
    // The good read that the gain counts from. None when the round set a starting value.
    pub since: Option<SystemTime>,
    pub gain: f64,
}

// The coleweight place that a round read, or None for a hidden SkyBlock API.
#[derive(Debug, Clone, PartialEq)]
pub struct CheckedPlace {
    pub uuid: PlayerUuid,
    pub at: SystemTime,
    pub place: Option<u32>,
}

#[derive(Default)]
pub struct ColeweightHistory {
    pub last_round: Option<SystemTime>,
    pub costs: Option<String>,
    pub profiles: Vec<ProfileWeight>,
    pub gains: Vec<ColeweightGain>,
    pub places: Vec<CheckedPlace>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ColeweightChange {
    // The time from which the day until the next round counts.
    Started(Option<SystemTime>),
    // The places of a round, whole.
    Places(Vec<CheckedPlace>),
    // The profiles whole, and the gains that the round adds. The store drops gains after `HISTORY_KEPT`.
    Counted {
        costs: Option<String>,
        profiles: Vec<ProfileWeight>,
        gains: Vec<ColeweightGain>,
    },
    // The players whose history goes.
    Forgotten(Vec<PlayerUuid>),
}

struct Highest {
    weight: f64,
    at: SystemTime,
}

// A `ColeweightGain` of one member.
struct Counted {
    at: SystemTime,
    since: Option<SystemTime>,
    gain: f64,
}

// What the rounds measured, for the leaderboards.
#[derive(Default)]
pub(super) struct ColeweightGains {
    // The highest weight of each profile since the last change of the cost table, by the name of
    // the profile, with the time of its last good read.
    highest: HashMap<PlayerUuid, HashMap<String, Highest>>,
    // The gain of each round with a good read of the member, by the start of the round. The first
    // one is 0, and shows since when the member has a history.
    gains: HashMap<PlayerUuid, Vec<Counted>>,
    // The start of the last round that counted.
    counted: Option<SystemTime>,
    // The cost table of the last round. None before the first one, and after a round in which the
    // table changed.
    costs: Option<String>,
}

// A round that read everyone, with its cost tables from before and after the reads.
pub(super) struct Reads {
    pub start: SystemTime,
    pub before: String,
    pub after: String,
    pub good: Vec<GoodRead>,
}

pub(super) struct GoodRead {
    pub uuid: PlayerUuid,
    pub at: SystemTime,
    pub read: Coleweight,
    // When the member last joined or left, as far as the bridge knows.
    pub moved: Option<SystemTime>,
}

pub(super) struct Gain {
    pub amount: f64,
    // Fewer than the days that somebody asked for while the member has less history.
    pub days: u32,
}

pub(super) struct Ranked {
    pub uuid: PlayerUuid,
    pub weight: f64,
    // Equal weights share a place, and the next one counts them all.
    pub place: usize,
}

fn days(count: u32) -> Duration {
    DAY * count
}

impl ColeweightGains {
    pub(super) fn new(history: ColeweightHistory) -> Self {
        let mut gains = Self {
            counted: history.gains.iter().map(|row| row.at).max(),
            costs: history.costs,
            ..Self::default()
        };
        for ProfileWeight {
            uuid,
            profile,
            weight,
            at,
        } in history.profiles
        {
            let profiles = gains.highest.entry(uuid).or_default();
            profiles.insert(profile, Highest { weight, at });
        }
        for ColeweightGain {
            uuid,
            at,
            since,
            gain,
        } in history.gains
        {
            let rows = gains.gains.entry(uuid).or_default();
            rows.push(Counted { at, since, gain });
        }
        gains
    }

    pub(super) fn counted(&self) -> Option<SystemTime> {
        self.counted
    }

    // Weights of two cost tables don't compare, so the first round with a new table sets new
    // starting values, and a round in which the table changed counts nothing.
    pub(super) fn round_ended(&mut self, reads: Reads) -> Action {
        let Reads {
            start,
            before,
            after,
            good,
        } = reads;
        if before != after {
            self.costs = None;
            return self.save(Vec::new());
        }
        if self.costs.as_ref() != Some(&before) {
            self.highest.clear();
            self.costs = Some(before);
        }
        let mut added = Vec::new();
        for GoodRead {
            uuid,
            at,
            read,
            moved,
        } in good
        {
            let profiles = self.highest.entry(uuid).or_default();
            // The first read of a profile is its starting value, and so is the first one after a
            // time outside the guild.
            let (last, since, gain) = match profiles.get(&read.profile) {
                Some(last) if moved.is_none_or(|moved| moved <= last.at || moved > at) => {
                    let gain = (read.weight - last.weight).max(0.0);
                    (last.weight, Some(last.at), gain)
                }
                Some(last) => (last.weight, None, 0.0),
                None => (read.weight, None, 0.0),
            };
            let highest = Highest {
                weight: last.max(read.weight),
                at,
            };
            profiles.insert(read.profile, highest);
            let rows = self.gains.entry(uuid).or_default();
            rows.push(Counted {
                at: start,
                since,
                gain,
            });
            added.push(ColeweightGain {
                uuid,
                at: start,
                since,
                gain,
            });
        }
        if !added.is_empty() {
            self.counted = Some(start);
        }
        added.sort_by_key(|row| row.uuid);
        self.save(added)
    }

    fn save(&self, gains: Vec<ColeweightGain>) -> Action {
        let mut profiles: Vec<ProfileWeight> = (self.highest.iter())
            .flat_map(|(uuid, profiles)| profiles.iter().map(move |profile| (*uuid, profile)))
            .map(|(uuid, (profile, highest))| ProfileWeight {
                uuid,
                profile: profile.clone(),
                weight: highest.weight,
                at: highest.at,
            })
            .collect();
        profiles.sort_by(|a, b| (a.uuid, &a.profile).cmp(&(b.uuid, &b.profile)));
        Action::Save(Part::Coleweight(ColeweightChange::Counted {
            costs: self.costs.clone(),
            profiles,
            gains,
        }))
    }

    fn weight(&self, uuid: PlayerUuid) -> Option<f64> {
        let weights = self.highest.get(&uuid)?.values();
        weights.map(|highest| highest.weight).max_by(f64::total_cmp)
    }

    // In the days up to the last round. None without a history of one day.
    pub(super) fn gain(&self, uuid: PlayerUuid, period: u32) -> Option<Gain> {
        let end = self.counted?;
        let gains = self.gains.get(&uuid)?;
        let first = gains.first()?.at;
        let history = end.duration_since(first).unwrap_or_default();
        let known = (1..=period).rev().find(|count| history >= days(*count))?;
        let start = end.checked_sub(days(period))?;
        // A competition moves the time of the daily round by less than a day, so a gain can lie on
        // both sides of the start. It counts whole if at least half of its time is after it, and
        // half a day is enough for one after a gap in the good reads.
        let counts = gains.iter().filter(|row| {
            let time = (row.at.duration_since(row.since.unwrap_or(row.at))).unwrap_or_default();
            (row.at.duration_since(start)).is_ok_and(|after| after * 2 >= time.min(DAY))
        });
        Some(Gain {
            amount: counts.map(|row| row.gain).sum(),
            days: known,
        })
    }

    // The gains of the rounds in these times, as far as they count from a good read in those.
    pub(super) fn gain_between(
        &self,
        uuid: PlayerUuid,
        rounds: RangeInclusive<SystemTime>,
        reads: Range<SystemTime>,
    ) -> f64 {
        (self.gains.get(&uuid).into_iter().flatten())
            .filter(|row| rounds.contains(&row.at))
            .filter(|row| row.since.is_some_and(|since| reads.contains(&since)))
            .map(|row| row.gain)
            .sum()
    }

    // The last good read since the last change of the cost table.
    pub(super) fn last_read(&self, uuid: PlayerUuid) -> Option<SystemTime> {
        let profiles = self.highest.get(&uuid)?.values();
        profiles.map(|highest| highest.at).max()
    }

    pub(super) fn knows_costs(&self, costs: &str) -> bool {
        self.costs.as_deref() == Some(costs)
    }
}

impl Core {
    // Only a member list or a leave line shows that a player is outside the guild. The departure
    // of a player who left while the bridge was offline counts from their last good read. The gains
    // of a running competition stay until its result, because the player can come back.
    pub(super) fn gains_outside(&mut self, now: Instant) -> Vec<Action> {
        let wall = self.wall_time(now);
        let competition = self.competitions.reads_since();
        let mut players: Vec<PlayerUuid> = (self.coleweight_gains.gains.iter())
            .filter(|(uuid, gains)| {
                let read = gains.last().map(|row| row.at);
                let left = self.departures.last(**uuid).max(read);
                let outside = left.and_then(|at| wall.duration_since(at).ok());
                let competes = competition
                    .zip(read)
                    .is_some_and(|(since, read)| read >= since);
                !competes
                    && self.sure_membership(**uuid) == Membership::Outside
                    && outside.is_some_and(|outside| outside >= KEPT_OUTSIDE)
            })
            .map(|(uuid, _)| *uuid)
            .collect();
        if players.is_empty() {
            return vec![];
        }
        players.sort();
        for uuid in &players {
            self.coleweight_gains.gains.remove(uuid);
            self.coleweight_gains.highest.remove(uuid);
        }
        vec![Action::Save(Part::Coleweight(ColeweightChange::Forgotten(
            players,
        )))]
    }

    pub(super) fn daily_read(&self) -> Option<String> {
        let at = self.coleweight_gains.counted()?;
        Some(format!("-# The last daily read was <t:{}:R>.", unix(at)))
    }

    // The members of the guild with a weight, from the highest to the lowest, and by name in a
    // place.
    pub(super) fn coleweight_board(&self) -> Vec<Ranked> {
        self.board(|uuid| self.coleweight_gains.weight(uuid))
    }

    // The same for the members who gained something in these days.
    pub(super) fn gains_board(&self, period: u32) -> Vec<Ranked> {
        self.board(|uuid| {
            let gain = self.coleweight_gains.gain(uuid, period)?;
            Some(gain.amount).filter(|amount| *amount > 0.0)
        })
    }

    // What the leaderboards know of a player. None for a player outside the guild.
    pub(super) fn member_gain(&self, uuid: PlayerUuid, period: u32) -> Option<Gain> {
        (self.settings.leaderboards() && self.membership(uuid) == Membership::In)
            .then(|| self.coleweight_gains.gain(uuid, period))?
    }

    // A gain needs two rounds.
    pub(super) fn any_gain_known(&self) -> bool {
        (self.members_to_read()).any(|uuid| self.coleweight_gains.gain(uuid, WEEK).is_some())
    }

    fn board(&self, value: impl Fn(PlayerUuid) -> Option<f64>) -> Vec<Ranked> {
        self.ranked((self.members_to_read()).filter_map(|uuid| Some((uuid, value(uuid)?))))
    }

    // From the highest to the lowest, and by name in a place.
    pub(super) fn ranked(&self, rows: impl Iterator<Item = (PlayerUuid, f64)>) -> Vec<Ranked> {
        let mut weights: Vec<(f64, String, PlayerUuid)> = rows
            .map(|(uuid, weight)| (weight, self.shown_name(&uuid).sort_key(), uuid))
            .collect();
        weights.sort_by(|(a, first, _), (b, second, _)| b.total_cmp(a).then(first.cmp(second)));
        let mut board: Vec<Ranked> = Vec::new();
        for (index, (weight, _, uuid)) in weights.into_iter().enumerate() {
            let place = match board.last() {
                Some(above) if above.weight == weight => above.place,
                _ => index + 1,
            };
            board.push(Ranked {
                uuid,
                weight,
                place,
            });
        }
        board
    }
}
