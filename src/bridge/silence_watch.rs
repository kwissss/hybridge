use std::time::{Duration, Instant};

// Hypixel sends a keepalive each second. A dead connection sends nothing and does not close,
// because azalea has no read timeout.
const SILENCE_LIMIT: Duration = Duration::from_secs(30);
// The client takes a reconnect on its next game tick, so a reconnect that brings neither a
// connect nor a disconnect for this long means that the client is stuck.
const STUCK_LIMIT: Duration = Duration::from_secs(120);

pub(super) enum Silence {
    Reconnect,
    Stop,
}

// The keepalives of one connection to Hypixel. The watch starts with the first keepalive in the
// game, and the HybridgeGameSilent alert of the chart covers a connection that never sends one.
#[derive(Default)]
pub(super) struct SilenceWatch {
    last_keepalive: Option<Instant>,
    reconnect_asked: Option<Instant>,
    stop_asked: bool,
}

impl SilenceWatch {
    pub(super) fn keepalive(&mut self, now: Instant) {
        self.last_keepalive = Some(now);
    }

    pub(super) fn reset(&mut self) {
        *self = Self::default();
    }

    // Each step comes once, because the next one waits for its outcome.
    pub(super) fn check(&mut self, now: Instant) -> Option<Silence> {
        if let Some(asked) = self.reconnect_asked {
            let stuck = !self.stop_asked && now.duration_since(asked) > STUCK_LIMIT;
            self.stop_asked |= stuck;
            return stuck.then_some(Silence::Stop);
        }
        let silent = self
            .last_keepalive
            .is_some_and(|last| now.duration_since(last) > SILENCE_LIMIT);
        if silent {
            self.reconnect_asked = Some(now);
        }
        silent.then_some(Silence::Reconnect)
    }
}
