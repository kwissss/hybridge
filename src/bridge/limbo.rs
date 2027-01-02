use std::time::{Duration, Instant};

use super::Core;
use super::send_queue::LineId;

// Hypixel can refuse `limbo`, lose it, or move the account out again right after it. Each
// `limbo` goes ahead of guild chat, so each one doubles the wait for the next one.
const FIRST_PAUSE: Duration = Duration::from_secs(10);
// Also how long the account stays in Limbo before the pauses start over.
const MAX_PAUSE: Duration = Duration::from_secs(300);

#[derive(Default)]
pub(super) struct Limbo {
    // Set from the first move out of Limbo.
    tries: Option<Tries>,
    // The last `limbo`, which can still wait in the send queue.
    line: Option<LineId>,
}

struct Tries {
    next: Instant,
    // The wait after the next try.
    pause: Duration,
    // When the account came back to Limbo, while it is there.
    arrived: Option<Instant>,
}

impl Limbo {
    pub(super) fn disconnected(&mut self) {
        self.tries = None;
    }
}

impl Core {
    // The tick at the end of each event sends a `limbo` that is due.
    pub(super) fn in_limbo(&mut self, in_limbo: bool, now: Instant) {
        if in_limbo {
            if let Some(tries) = &mut self.limbo.tries {
                tries.arrived.get_or_insert(now);
            }
            self.drop_waiting_limbo();
            return;
        }
        let tries = self.limbo.tries.get_or_insert(Tries {
            next: now,
            pause: FIRST_PAUSE,
            arrived: None,
        });
        if let Some(arrived) = tries.arrived.take()
            && now.duration_since(arrived) >= MAX_PAUSE
        {
            tries.next = now;
            tries.pause = FIRST_PAUSE;
        }
    }

    pub(super) fn limbo_tick(&mut self, now: Instant) {
        if self.message_privacy.keeps_in_lobby() {
            return;
        }
        let Some(tries) = &mut self.limbo.tries else {
            return;
        };
        if tries.arrived.is_some() || now < tries.next {
            return;
        }
        tries.next = now + tries.pause;
        tries.pause = (tries.pause * 2).min(MAX_PAUSE);
        self.send_to_limbo();
    }

    // The next tick sends the first `limbo`, and the pauses start over.
    pub(super) fn return_to_limbo(&mut self, now: Instant) {
        self.limbo.tries = Some(Tries {
            next: now,
            pause: FIRST_PAUSE,
            arrived: None,
        });
    }

    pub(super) fn send_to_limbo(&mut self) -> LineId {
        self.drop_waiting_limbo();
        let line = self.send_queue.push_fixed_first("limbo");
        self.limbo.line = Some(line);
        line
    }

    // A `limbo` in Limbo can cut the bridge account off from guild chat for a moment.
    pub(super) fn drop_waiting_limbo(&mut self) {
        if let Some(line) = self.limbo.line.take() {
            self.send_queue.remove(line);
        }
    }
}
