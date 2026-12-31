use std::time::{Duration, Instant};

// Any member can cause a read, so a failed one stops the next one for this long.
const PAUSE: Duration = Duration::from_secs(60);

// An answer that a command reads when it needs it, as the last good read left it. The field that
// holds it says once, where it is made, how long an answer counts.
pub(super) struct Cached<T> {
    counts: Duration,
    old_counts: bool,
    read: Option<(Instant, T)>,
    failed_at: Option<Instant>,
}

pub(super) enum State<T> {
    Ready(T),
    // No answer counts, and it is too early for the next read.
    Failed,
    Missing,
}

impl<T> State<T> {
    pub fn ready(self) -> Option<T> {
        match self {
            State::Ready(answer) => Some(answer),
            State::Failed | State::Missing => None,
        }
    }

    pub fn is_missing(&self) -> bool {
        matches!(self, State::Missing)
    }
}

impl<T> Cached<T> {
    // For data that must not be old, such as a price. An answer counts for the given time.
    pub fn fresh_only(counts: Duration) -> Self {
        Self {
            counts,
            old_counts: false,
            read: None,
            failed_at: None,
        }
    }

    // For data that changes rarely, such as a name. An older answer counts too while a failed read
    // stops the next one.
    pub fn old_after_failure(counts: Duration) -> Self {
        Self {
            old_counts: true,
            ..Self::fresh_only(counts)
        }
    }

    pub fn state(&self, now: Instant) -> State<&T> {
        let within = |at: Instant, time| now.duration_since(at) < time;
        let failed = self.failed_at.is_some_and(|at| within(at, PAUSE));
        match &self.read {
            Some((at, answer)) if within(*at, self.counts) || (failed && self.old_counts) => {
                State::Ready(answer)
            }
            _ if failed => State::Failed,
            _ => State::Missing,
        }
    }

    // None after a failed read, which keeps the old answer.
    pub fn store(&mut self, answer: Option<T>, now: Instant) {
        match answer {
            Some(answer) => {
                self.read = Some((now, answer));
                self.failed_at = None;
            }
            None => self.failed_at = Some(now),
        }
    }

    // The answer of the last good read, also one that no longer counts.
    pub fn at_any_age(&self) -> Option<&T> {
        self.read.as_ref().map(|(_, answer)| answer)
    }
}
