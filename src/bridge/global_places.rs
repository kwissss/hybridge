use std::collections::HashMap;
use std::time::{Duration, Instant, SystemTime};

use super::auto_ranks::DAY;
use super::coleweight::{Reading, Unread};
use super::{Action, CheckedPlace, ColeweightChange, Core, Part, PlayerUuid};

// Between an answer of ninjune.dev and the next read that nobody waits for. A small service gets
// a guild's reads one at a time.
const PAUSE: Duration = Duration::from_secs(2);
// How long a round, a run, or a preview waits for the throttles of ninjune.dev in all. A throttle
// that lasts longer than what is left fails the members still to read at once, so a run goes on
// and one alert counts them all.
const WAITS: Duration = Duration::from_secs(300);

// The Coleweight places of the members, which the rounds of the leaderboards and automatic ranks
// share. Each of them gives the members to read on each tick, so no list is kept here.
#[derive(Default)]
pub(super) struct GlobalPlaces {
    // With the time from which the read counts for a day. The place is None while the member's
    // SkyBlock API is hidden.
    known: HashMap<PlayerUuid, (SystemTime, Option<u32>)>,
    // Since the last round, run, or preview that started the reads again.
    unread: HashMap<PlayerUuid, Unread>,
    reading: Option<PlayerUuid>,
    next_at: Option<Instant>,
    // The time spent on throttles, up to the end of the last one.
    waited: Duration,
    throttled_until: Option<Instant>,
}

pub(super) enum PlaceRead {
    Known(Option<u32>),
    Unread(Unread),
    Missing,
}

fn counts(at: SystemTime, wall: SystemTime) -> bool {
    wall.duration_since(at).unwrap_or_default() < DAY
}

impl GlobalPlaces {
    // The places that the last round of the leaderboards read.
    pub(super) fn new(places: &[CheckedPlace]) -> Self {
        let known = places.iter().map(|row| (row.uuid, (row.at, row.place)));
        Self {
            known: known.collect(),
            ..Self::default()
        }
    }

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
            _ => (self.unread.get(&uuid)).map_or(PlaceRead::Missing, |why| PlaceRead::Unread(*why)),
        }
    }

    // None also while the member's SkyBlock API is hidden.
    pub(super) fn last_read(&self, uuid: PlayerUuid) -> Option<u32> {
        self.known.get(&uuid).and_then(|&(_, place)| place)
    }

    pub(super) fn read_at(&self, uuid: PlayerUuid) -> Option<SystemTime> {
        self.known.get(&uuid).map(|&(at, _)| at)
    }

    // For a new run or a new round.
    pub(super) fn reads_started(&mut self, wall: SystemTime) {
        self.known.retain(|_, (at, _)| counts(*at, wall));
        self.retry_failed();
        self.forget_waits();
    }

    pub(super) fn retry_failed(&mut self) {
        self.unread.clear();
    }

    pub(super) fn forget_waits(&mut self) {
        self.waited = Duration::ZERO;
        self.throttled_until = None;
    }

    // The member needs a read like one who was never read.
    pub(super) fn forget(&mut self, uuid: PlayerUuid) {
        self.known.remove(&uuid);
        self.unread.remove(&uuid);
    }

    pub(super) fn reading(&self) -> bool {
        self.reading.is_some()
    }

    pub(super) fn failed(&self, uuid: PlayerUuid) -> bool {
        self.unread.contains_key(&uuid)
    }

    // Whether the wait until this end is longer than a round, a run, or a preview has left.
    pub(super) fn waits_too_long(&mut self, ends: Instant, now: Instant) -> bool {
        let from = self.throttled_until.map_or(now, |counted| counted.max(now));
        self.waited = (self.waited).saturating_add(ends.saturating_duration_since(from));
        self.throttled_until = Some(ends);
        self.waited > WAITS
    }

    // Whether the answer was for the read that is on its way here. The place counts from the given
    // time.
    pub(super) fn answered(
        &mut self,
        uuid: PlayerUuid,
        reading: &Reading,
        at: SystemTime,
        now: Instant,
    ) -> bool {
        if self.reading != Some(uuid) {
            return false;
        }
        self.reading = None;
        self.next_at = Some(now + PAUSE);
        match reading.unread() {
            Some(why) => {
                self.unread.insert(uuid, why);
            }
            None => {
                self.known.insert(uuid, (at, reading.place()));
            }
        }
        true
    }
}

impl Core {
    // None also while Coleweight is off, so nobody meets a place then.
    pub(super) fn known_place(&self, uuid: PlayerUuid, now: Instant) -> Option<u32> {
        match self.global_places.read(uuid, self.wall_time(now)) {
            PlaceRead::Known(place) if self.settings.coleweight() => place,
            _ => None,
        }
    }

    // Reads the first one. A throttle that lasts too long fails them all instead.
    pub(super) fn read_place(&mut self, missing: &[PlayerUuid], now: Instant) -> Vec<Action> {
        let places = &mut self.global_places;
        let Some(&uuid) = missing.first() else {
            return vec![];
        };
        if places.reading.is_some() {
            return vec![];
        }
        if let Some(ends) = self.fetches.coleweight_throttled(now) {
            if places.waits_too_long(ends, now) {
                (places.unread).extend(missing.iter().map(|&uuid| (uuid, Unread::Failed)));
            }
            return vec![];
        }
        if places.next_at.is_some_and(|at| now < at) {
            return vec![];
        }
        // Noted first, because an answer that still counts comes at once.
        places.reading = Some(uuid);
        self.ask_coleweight(uuid, now)
    }

    // A run counts a known place for a day, so without this it could miss the place that /nextrank
    // showed since. The same place again changes nothing, also from a cached answer.
    pub(super) fn rank_place_changed(&mut self, uuid: PlayerUuid, reading: &Reading, now: Instant) {
        if reading.unread().is_some() {
            return;
        }
        let place = reading.place();
        let wall = self.wall_time(now);
        let places = &mut self.global_places;
        if !matches!(places.read(uuid, wall), PlaceRead::Known(known) if known == place) {
            places.known.insert(uuid, (wall, place));
        }
    }
}
