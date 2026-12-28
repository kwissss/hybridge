use std::time::{Duration, Instant};

use super::Core;
use super::send_queue::LineId;

// Hypixel can refuse `limbo` or lose it, and each try doubles the wait for the next one.
const FIRST_PAUSE: Duration = Duration::from_secs(10);
const MAX_PAUSE: Duration = Duration::from_secs(300);

#[derive(Default)]
pub(super) struct Limbo {
    // Set from the moment when the bridge account was seen elsewhere until it is in Limbo.
    away: Option<Away>,
    // The last `limbo`, which can still wait in the send queue.
    line: Option<LineId>,
}

struct Away {
    next_try: Instant,
    pause: Duration,
}

impl Limbo {
    pub(super) fn disconnected(&mut self) {
        self.away = None;
    }
}

impl Core {
    pub(super) fn in_limbo(&mut self, in_limbo: bool, now: Instant) {
        if in_limbo {
            self.limbo.away = None;
            self.drop_waiting_limbo();
        } else if self.limbo.away.is_none() {
            self.send_to_limbo();
            self.limbo.away = Some(Away {
                next_try: now + FIRST_PAUSE,
                pause: FIRST_PAUSE,
            });
        }
    }

    pub(super) fn limbo_tick(&mut self, now: Instant) {
        let Some(away) = &mut self.limbo.away else {
            return;
        };
        if now < away.next_try {
            return;
        }
        away.pause = (away.pause * 2).min(MAX_PAUSE);
        away.next_try = now + away.pause;
        self.send_to_limbo();
    }

    pub(super) fn send_to_limbo(&mut self) {
        self.drop_waiting_limbo();
        self.limbo.line = Some(self.send_queue.push_fixed_first("limbo"));
    }

    // A `limbo` in Limbo can cut the bridge account off from guild chat for a moment.
    fn drop_waiting_limbo(&mut self) {
        if let Some(line) = self.limbo.line.take() {
            self.send_queue.remove(line);
        }
    }
}
