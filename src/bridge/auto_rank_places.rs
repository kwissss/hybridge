use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant, SystemTime};

use super::auto_ranks::{AutoRanks, DAY};
use super::cards::{YELLOW, alert};
use super::coleweight::Reading;
use super::{Action, AlertKind, CheckedPlace, ColeweightChange, Core, Part, PlayerUuid};

// Between an answer of ninjune.dev and the next read that nobody waits for. A small service gets
// a guild's reads one at a time.
const PAUSE: Duration = Duration::from_secs(2);
// How long a run or a preview waits for the throttles of ninjune.dev in all.
const WAITS: Duration = Duration::from_secs(300);

// The global places of the members on the ladder.
#[derive(Default)]
pub(super) struct RankPlaces {
    // With the time from which the read counts for a day. The place is None while the member's
    // SkyBlock API is hidden.
    known: HashMap<PlayerUuid, (SystemTime, Option<u32>)>,
    // Since the last run or preview started.
    failed: HashSet<PlayerUuid>,
    // The members whose place the run that is on reads again before it demotes them.
    pub(super) again: HashSet<PlayerUuid>,
    reading: Option<PlayerUuid>,
    next_at: Option<Instant>,
    // The time that the last run or preview waited for throttles, up to the end of the last one.
    waited: Duration,
    throttled_until: Option<Instant>,
    // The last run had a failed read, and its alert went out.
    alerted: bool,
}

pub(super) enum PlaceRead {
    Known(Option<u32>),
    Failed,
    Missing,
}

fn counts(at: SystemTime, wall: SystemTime) -> bool {
    wall.duration_since(at).unwrap_or_default() < DAY
}

impl AutoRanks {
    // The places that the last round of the leaderboards read.
    pub(super) fn with_places(mut self, places: &[CheckedPlace]) -> Self {
        let known = places.iter().map(|row| (row.uuid, (row.at, row.place)));
        self.places.known = known.collect();
        self
    }
}

impl RankPlaces {
    // For a save at the end of a round, so a run after a restart takes its places too.
    pub(super) fn save(&self) -> Action {
        let mut places: Vec<CheckedPlace> = (self.known.iter())
            .map(|(&uuid, &(at, place))| CheckedPlace { uuid, at, place })
            .collect();
        places.sort_by_key(|row| row.uuid);
        Action::Save(Part::Coleweight(ColeweightChange::Places(places)))
    }

    pub(super) fn read(&self, uuid: PlayerUuid, wall: SystemTime) -> PlaceRead {
        match self.known.get(&uuid) {
            Some((at, place)) if counts(*at, wall) => PlaceRead::Known(*place),
            _ if self.failed.contains(&uuid) => PlaceRead::Failed,
            _ => PlaceRead::Missing,
        }
    }

    pub(super) fn read_at(&self, uuid: PlayerUuid) -> Option<SystemTime> {
        self.known.get(&uuid).map(|&(at, _)| at)
    }

    // For a new run or a new round.
    fn reads_started(&mut self, wall: SystemTime) {
        self.known.retain(|_, (at, _)| counts(*at, wall));
        self.failed.clear();
        self.forget_waits();
    }

    pub(super) fn reading(&self) -> bool {
        self.reading.is_some()
    }

    pub(super) fn failed(&self, uuid: PlayerUuid) -> bool {
        self.failed.contains(&uuid)
    }

    fn forget_waits(&mut self) {
        self.waited = Duration::ZERO;
        self.throttled_until = None;
    }

    // Whether the wait until this end is longer than a round, a run, or a preview has left.
    pub(super) fn waits_too_long(&mut self, ends: Instant, now: Instant) -> bool {
        let from = self.throttled_until.map_or(now, |counted| counted.max(now));
        self.waited = (self.waited).saturating_add(ends.saturating_duration_since(from));
        self.throttled_until = Some(ends);
        self.waited > WAITS
    }
}

impl Core {
    // None also while coleweight is off, so nobody meets a place then.
    pub(super) fn known_place(&self, uuid: PlayerUuid, now: Instant) -> Option<u32> {
        match self.auto_ranks.places.read(uuid, self.wall_time(now)) {
            PlaceRead::Known(place) if self.settings.coleweight() => place,
            _ => None,
        }
    }

    // A round that is on goes on, and the run takes its places.
    pub(super) fn places_run_started(&mut self, wall: SystemTime) {
        if !self.coleweight_rounds.running() {
            self.auto_ranks.places.reads_started(wall);
        }
    }

    // For a new preview. A run that is on keeps its limit, and a round reads nobody twice.
    pub(super) fn retry_places(&mut self) {
        if self.coleweight_rounds.running() {
            return;
        }
        let running = self.auto_ranks.run_since().is_some();
        let places = &mut self.auto_ranks.places;
        places.failed.clear();
        if !running {
            places.forget_waits();
        }
    }

    // A kept place can be almost a day old, and the member can have turned the API on or climbed
    // since. So right before a demotion, the run forgets the place once and reads it like a missing
    // one.
    pub(super) fn forget_places_of_demotions(&mut self, uuids: &[PlayerUuid]) {
        let places = &mut self.auto_ranks.places;
        for uuid in uuids {
            places.known.remove(uuid);
            places.failed.remove(uuid);
            places.again.insert(*uuid);
        }
    }

    // For automatic ranks, which wait for a round that is on, because it reads their members too.
    pub(super) fn fetch_places(&mut self, missing: &[PlayerUuid], now: Instant) -> Vec<Action> {
        if self.coleweight_rounds.running() {
            return vec![];
        }
        self.read_place(missing, now)
    }

    // Reads the first one. A throttle that lasts too long fails them all instead.
    pub(super) fn read_place(&mut self, missing: &[PlayerUuid], now: Instant) -> Vec<Action> {
        let places = &mut self.auto_ranks.places;
        let Some(&uuid) = missing.first() else {
            return vec![];
        };
        if places.reading.is_some() {
            return vec![];
        }
        if let Some(ends) = self.fetches.coleweight_throttled(now) {
            if places.waits_too_long(ends, now) {
                places.failed.extend(missing);
            }
            return vec![];
        }
        if places.next_at.is_some_and(|at| now < at) {
            return vec![];
        }
        places.reading = Some(uuid);
        self.ask_coleweight(uuid, now)
    }

    pub(super) fn rank_place_found(&mut self, uuid: PlayerUuid, reading: &Reading, now: Instant) {
        if self.auto_ranks.places.reading != Some(uuid) {
            return;
        }
        let wall = self.wall_time(now);
        // The reads of a round or a run count from its start, so the one a day later reads them
        // again.
        let at = (self.coleweight_rounds.since())
            .or(self.auto_ranks.run_since())
            .unwrap_or(wall);
        if *reading != Reading::Failed {
            self.coleweight_rounds.read(uuid, wall, reading);
        }
        let places = &mut self.auto_ranks.places;
        places.reading = None;
        places.next_at = Some(now + PAUSE);
        if *reading == Reading::Failed {
            places.failed.insert(uuid);
        } else {
            places.known.insert(uuid, (at, reading.place()));
        }
    }

    // A run counts a known place for a day, so without this it could miss the place that /nextrank
    // showed since. The same place again changes nothing, also from a cached answer.
    pub(super) fn rank_place_changed(&mut self, uuid: PlayerUuid, reading: &Reading, now: Instant) {
        if *reading == Reading::Failed {
            return;
        }
        let place = reading.place();
        let wall = self.wall_time(now);
        let places = &mut self.auto_ranks.places;
        if !matches!(places.read(uuid, wall), PlaceRead::Known(known) if known == place) {
            places.known.insert(uuid, (wall, place));
        }
    }

    // One alert until a run goes through without a failed read.
    pub(super) fn places_checked(&mut self, failed: usize) -> Option<Action> {
        let alerted = std::mem::replace(&mut self.auto_ranks.places.alerted, failed > 0);
        if failed == 0 || alerted {
            return None;
        }
        let members = match failed {
            1 => "1 member".into(),
            count => format!("{count} members"),
        };
        let text = format!(
            "Automatic ranks couldn't check the coleweight of {members}, so they stay at their \
             rank. The next daily run tries again."
        );
        Some(Action::alert(
            AlertKind::AutoRanksUnchecked,
            alert(text, YELLOW),
        ))
    }
}
