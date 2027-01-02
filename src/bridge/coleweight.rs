use std::collections::HashMap;
use std::time::{Duration, Instant};

use serde_json::Value;

use super::answer_style::thousands;
use super::cached::Cached;
use super::fetches::{Fetch, unavailable};
use super::{Action, Core, PlayerUuid};

// Any member can cause a read, so every answer, also a failed one, counts for this long.
const COUNTS: Duration = Duration::from_secs(60);
const LEADERBOARD_COUNTS: Duration = Duration::from_secs(600);
// How many places the public leaderboard gives.
pub(super) const LEADERBOARD_PLACES: u32 = 5_000;

// A player's Coleweight, a weight for mining, as ninjune.dev gives it. Hybridge never works out a
// weight itself. The weight is the one of the named profile, and the place may belong to another
// profile.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Coleweight {
    pub weight: f64,
    // The Coleweight place, which starts at 1.
    pub place: u32,
    // 13.33 is the top 13.33% of the leaderboard.
    pub percentile: f64,
    pub profile: String,
    // The answer lists exactly one profile, so the weight and the place belong together.
    pub only_profile: bool,
    pub experience: f64,
    pub powder: f64,
    pub collections: f64,
    pub rest: f64,
}

// The weight of a player, to compare with the one at a better place.
#[derive(Clone, Copy)]
pub(super) enum OwnWeight {
    // The leaderboard gives the weight at this place.
    AtPlace(u32),
    Exact(f64),
}

impl Coleweight {
    // None when the weight can belong to another profile than the place, and the leaderboard does
    // not have the place.
    pub(super) fn own_weight(&self) -> Option<OwnWeight> {
        if self.only_profile {
            Some(OwnWeight::Exact(self.weight))
        } else {
            (self.place <= LEADERBOARD_PLACES).then_some(OwnWeight::AtPlace(self.place))
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Reading {
    Good(Coleweight),
    // The player's SkyBlock API shows no mining experience or no collections, so the weight and
    // the place are wrong.
    Hidden,
    // The service answered that it has no Coleweight for the player. It gives no cause, so this
    // costs nobody a rank, as a hidden API can.
    Refused,
    Failed,
}

// Why the place of a player is not known.
#[derive(Clone, Copy)]
pub(super) enum Unread {
    Refused,
    Failed,
}

impl Reading {
    // None for a player without one, whose SkyBlock API is hidden or whose read failed.
    pub(super) fn place(&self) -> Option<u32> {
        match self {
            Reading::Good(read) => Some(read.place),
            Reading::Hidden | Reading::Refused | Reading::Failed => None,
        }
    }

    // None for a reading that says whether the player has a place.
    pub(super) fn unread(&self) -> Option<Unread> {
        match self {
            Reading::Good(_) | Reading::Hidden => None,
            Reading::Refused => Some(Unread::Refused),
            Reading::Failed => Some(Unread::Failed),
        }
    }

    // None when the player's SkyBlock API is hidden.
    pub(super) fn found(&self) -> Result<Option<Coleweight>, String> {
        match self {
            Reading::Good(read) => Ok(Some(read.clone())),
            Reading::Hidden => Ok(None),
            Reading::Refused => Err("ninjune.dev has no Coleweight for this player.".into()),
            Reading::Failed => Err(no_answer()),
        }
    }

    fn of(body: &str) -> Self {
        let Ok(json) = serde_json::from_str(body) else {
            return Reading::Failed;
        };
        // The service sends its errors with status 200 too, and each one lacks the fields of a
        // Coleweight. Only these two codes are about the player. The codes 429 and 502 stand for a
        // throttle or an outage of Hypixel, and an unknown code may do so too.
        Self::read(&json).unwrap_or_else(|| match json["code"].as_u64() {
            Some(101 | 404) if json["error"].is_string() => Reading::Refused,
            _ => Reading::Failed,
        })
    }

    fn read(json: &Value) -> Option<Self> {
        let total = |category: &str| json[category]["total"].as_f64();
        let (experience, collections) = (total("experience")?, total("collection")?);
        let (powder, rest) = (total("powder")?, total("miscellaneous")?);
        let place = json["rank"].as_u64().filter(|place| *place > 0)?;
        let read = Coleweight {
            weight: json["coleweight"].as_f64()?,
            place: u32::try_from(place).ok()?,
            percentile: json["percentile"].as_f64()?,
            profile: json["profile"].as_str()?.into(),
            only_profile: (json["profiles"].as_array()).is_some_and(|all| all.len() == 1),
            experience,
            powder,
            collections,
            rest,
        };
        Some(if experience > 0.0 && collections > 0.0 {
            Reading::Good(read)
        } else {
            Reading::Hidden
        })
    }
}

pub(super) struct ColeweightReads {
    // The last answer about each player, with its time.
    answers: HashMap<PlayerUuid, (Instant, Reading)>,
    // The weight of each place on the leaderboard, from the first one on.
    weights: Cached<Vec<f64>>,
}

impl Default for ColeweightReads {
    fn default() -> Self {
        Self {
            answers: HashMap::new(),
            weights: Cached::fresh_only(LEADERBOARD_COUNTS),
        }
    }
}

impl ColeweightReads {
    pub(super) fn forget_answers(&mut self) {
        self.answers.clear();
    }
}

// A lower number is a better place, so the lowest place that counts gives a top.
pub(super) fn meets_place(place: Option<u32>, lowest: u32) -> bool {
    place.is_some_and(|place| place <= lowest)
}

pub(super) fn top(lowest: u32) -> String {
    format!("the top {}", thousands(u64::from(lowest)))
}

pub(super) fn no_answer() -> String {
    unavailable(&Fetch::ColeweightLeaderboard)
}

impl Core {
    // For a read that somebody waits for. A feature keeps its entry in its own state first,
    // because an answer that still counts comes at once. While Coleweight is off, every read fails.
    pub(super) fn ask_coleweight(&mut self, uuid: PlayerUuid, now: Instant) -> Vec<Action> {
        if !self.settings.coleweight() {
            return self.coleweight_answered(uuid, &Reading::Failed, now);
        }
        if let Some((at, reading)) = self.coleweight.answers.get(&uuid)
            && now.duration_since(*at) < COUNTS
        {
            let reading = reading.clone();
            return self.coleweight_answered(uuid, &reading, now);
        }
        self.fetch_unless_paused(Fetch::Coleweight(uuid), now)
            .unwrap_or_else(|| self.coleweight_answered(uuid, &Reading::Failed, now))
    }

    // The read of the leaderboard that must come first. None when it is there, and while it can't
    // be read.
    pub(super) fn ask_leaderboard(&mut self, now: Instant) -> Option<Vec<Action>> {
        let reads = self.settings.coleweight() && self.coleweight.weights.state(now).is_missing();
        reads
            .then(|| self.fetch_unless_paused(Fetch::ColeweightLeaderboard, now))
            .flatten()
    }

    // The Coleweight that a player with this weight still needs for the place.
    pub(super) fn missing_coleweight(
        &self,
        own: OwnWeight,
        place: u32,
        now: Instant,
    ) -> Option<f64> {
        let weights = self.coleweight.weights.state(now).ready()?;
        let weight_at = |place: u32| {
            let index = usize::try_from(place).ok()?.checked_sub(1)?;
            weights.get(index).copied()
        };
        let own = match own {
            OwnWeight::AtPlace(place) => weight_at(place)?,
            OwnWeight::Exact(weight) => weight,
        };
        let missing = weight_at(place)? - own;
        (missing > 0.0).then_some(missing)
    }

    pub(super) fn leaderboard_fetched(&mut self, body: Option<&str>, now: Instant) -> Vec<Action> {
        let weights = body.and_then(|body| serde_json::from_str(body).ok());
        self.coleweight.weights.store(weights, now);
        self.next_rank_leaderboard(now)
    }

    pub(super) fn coleweight_fetched(
        &mut self,
        uuid: PlayerUuid,
        body: Option<&str>,
        now: Instant,
    ) -> Vec<Action> {
        let reading = body.map_or(Reading::Failed, Reading::of);
        let answers = &mut self.coleweight.answers;
        answers.retain(|_, (at, _)| now.duration_since(*at) < COUNTS);
        answers.insert(uuid, (now, reading.clone()));
        self.coleweight_answered(uuid, &reading, now)
    }

    // Each feature takes the entries that waited for the answer from its own state.
    fn coleweight_answered(
        &mut self,
        uuid: PlayerUuid,
        reading: &Reading,
        now: Instant,
    ) -> Vec<Action> {
        let mut actions = self.coleweight_shown(uuid, reading);
        actions.extend(self.requirements_place_found(uuid, reading, now));
        actions.extend(self.join_coleweight_found(uuid, reading, now));
        actions.extend(self.sign_up_place_found(uuid, reading, now));
        let wall = self.wall_time(now);
        // The reads of a round or a run count from its start, so the one a day later reads them
        // again.
        let at = (self.coleweight_rounds.since())
            .or(self.auto_ranks.run_since())
            .unwrap_or(wall);
        if self.global_places.answered(uuid, reading, at, now) && reading.unread().is_none() {
            self.coleweight_rounds.read(uuid, wall, reading);
        }
        actions.extend(self.next_rank_place(uuid, reading, now));
        actions
    }
}
