use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use crate::bridge::StopReason;

// The core beats at least every 100 ms tick. It also waits for room in the role sync queue,
// which Discord's rate limits can hold up for minutes when all links sync again.
const STALL: Duration = Duration::from_secs(300);

// When the core last finished an event, so that the liveness probe catches a stuck core.
pub struct Heartbeat {
    start: Instant,
    last: AtomicU64,
}

impl Heartbeat {
    pub fn new(now: Instant) -> Self {
        Self {
            start: now,
            last: AtomicU64::new(0),
        }
    }

    pub fn beat(&self, now: Instant) {
        self.last.store(
            millis(now.saturating_duration_since(self.start)),
            Ordering::Relaxed,
        );
    }

    pub fn live(&self, now: Instant) -> bool {
        let last = self.last.load(Ordering::Relaxed);
        millis(now.saturating_duration_since(self.start)).saturating_sub(last) <= millis(STALL)
    }

    pub fn stall(&self, now: Instant) -> Option<StopReason> {
        (!self.live(now)).then_some(StopReason::CoreStalled)
    }
}

fn millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::Heartbeat;
    use crate::bridge::StopReason;

    #[test]
    fn a_new_heartbeat_is_live() {
        let start = Instant::now();
        assert!(Heartbeat::new(start).live(start));
    }

    #[test]
    fn the_core_is_live_until_it_misses_five_minutes_of_beats() {
        let start = Instant::now();
        let heartbeat = Heartbeat::new(start);
        let beat = start + Duration::from_secs(600);
        heartbeat.beat(beat);
        let cases = [
            (Duration::ZERO, true),
            (Duration::from_secs(299), true),
            (Duration::from_secs(300), true),
            (Duration::from_secs(301), false),
            (Duration::from_secs(3600), false),
        ];
        for (since, live) in cases {
            assert_eq!(heartbeat.live(beat + since), live, "{since:?}");
        }
    }

    #[test]
    fn a_beat_after_a_stall_makes_the_core_live_again() {
        let start = Instant::now();
        let heartbeat = Heartbeat::new(start);
        let stalled = start + Duration::from_secs(400);
        assert!(!heartbeat.live(stalled));
        heartbeat.beat(stalled);
        assert!(heartbeat.live(stalled + Duration::from_secs(1)));
    }

    #[test]
    fn a_heartbeat_older_than_five_minutes_stops_the_bridge() {
        let start = Instant::now();
        let heartbeat = Heartbeat::new(start);
        let cases = [
            (Duration::from_secs(300), None),
            (Duration::from_secs(301), Some(StopReason::CoreStalled)),
        ];
        for (since, stop) in cases {
            assert_eq!(heartbeat.stall(start + since), stop, "{since:?}");
        }
    }
}
