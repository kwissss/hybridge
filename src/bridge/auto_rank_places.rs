use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant, SystemTime};

use super::auto_ranks::DAY;
use super::cards::{YELLOW, alert};
use super::coleweight::{Coleweight, Reading};
use super::{Action, AlertKind, Core, PlayerUuid};

// Between an answer of ninjune.dev and the next read that nobody waits for. A small service gets
// a guild's reads one at a time.
const PAUSE: Duration = Duration::from_secs(2);
// How long a run or a preview waits for ninjune.dev in all, from its first 429.
const WAITS: Duration = Duration::from_secs(300);

// The global coleweight places of the members on the ladder.
#[derive(Default)]
pub(super) struct RankPlaces {
    // With the time from which the read counts for a day. The place is None while the member's
    // SkyBlock API is hidden.
    known: HashMap<PlayerUuid, (SystemTime, Option<u32>)>,
    // Since the last run or preview started.
    failed: HashSet<PlayerUuid>,
    reading: Option<PlayerUuid>,
    next_at: Option<Instant>,
    // The end of WAITS, once the last run or preview met a throttle.
    waits_until: Option<Instant>,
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

impl RankPlaces {
    pub(super) fn read(&self, uuid: PlayerUuid, wall: SystemTime) -> PlaceRead {
        match self.known.get(&uuid) {
            Some((at, place)) if counts(*at, wall) => PlaceRead::Known(*place),
            _ if self.failed.contains(&uuid) => PlaceRead::Failed,
            _ => PlaceRead::Missing,
        }
    }

    pub(super) fn run_started(&mut self, wall: SystemTime) {
        self.known.retain(|_, (at, _)| counts(*at, wall));
        self.failed.clear();
        self.waits_until = None;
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

    // For a new preview. A run that is on keeps its limit.
    pub(super) fn retry_places(&mut self) {
        let running = self.auto_ranks.run_since().is_some();
        let places = &mut self.auto_ranks.places;
        places.failed.clear();
        if !running {
            places.waits_until = None;
        }
    }

    // Reads the first one. A throttle that lasts too long fails them all instead.
    pub(super) fn fetch_places(&mut self, missing: &[PlayerUuid], now: Instant) -> Vec<Action> {
        let places = &mut self.auto_ranks.places;
        let Some(&uuid) = missing.first() else {
            return vec![];
        };
        if places.reading.is_some() {
            return vec![];
        }
        if let Some(ends) = self.fetches.coleweight_throttled(now) {
            if ends > *places.waits_until.get_or_insert(now + WAITS) {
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
        // The reads of a run count from its start, so the run a day later reads them again.
        let at = self
            .auto_ranks
            .run_since()
            .unwrap_or_else(|| self.wall_time(now));
        let places = &mut self.auto_ranks.places;
        places.reading = None;
        places.next_at = Some(now + PAUSE);
        match reading {
            Reading::Good(Coleweight { place, .. }) => {
                places.known.insert(uuid, (at, Some(*place)));
            }
            Reading::Hidden => {
                places.known.insert(uuid, (at, None));
            }
            Reading::Failed => {
                places.failed.insert(uuid);
            }
        }
    }

    // A run counts a known place for a day, so without this it could miss the place that /nextrank
    // showed since. The same place again changes nothing, also from a cached answer.
    pub(super) fn rank_place_changed(&mut self, uuid: PlayerUuid, reading: &Reading, now: Instant) {
        let place = match reading {
            Reading::Good(Coleweight { place, .. }) => Some(*place),
            Reading::Hidden => None,
            Reading::Failed => return,
        };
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
