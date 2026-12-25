use std::time::{Duration, Instant};

// Any member can cause a read, so a failed one stops the next one for this long.
const PAUSE: Duration = Duration::from_secs(60);

// An answer that a command reads when it needs it, as the last good read left it.
pub(super) struct Cached<T> {
    read: Option<(Instant, T)>,
    failed_at: Option<Instant>,
}

impl<T> Default for Cached<T> {
    fn default() -> Self {
        Self {
            read: None,
            failed_at: None,
        }
    }
}

#[derive(PartialEq)]
pub(super) enum State {
    Ready,
    // No answer counts, and it is too early for the next read.
    Failed,
    Missing,
}

impl<T> Cached<T> {
    // An answer counts for the given time.
    pub fn state(&self, counts: Duration, now: Instant) -> State {
        let within = |at: Instant, time| now.duration_since(at) < time;
        if (self.read.as_ref()).is_some_and(|(at, _)| within(*at, counts)) {
            State::Ready
        } else if self.failed_at.is_some_and(|at| within(at, PAUSE)) {
            State::Failed
        } else {
            State::Missing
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

    // The answer of the last good read, however old it is.
    pub fn value(&self) -> Option<&T> {
        self.read.as_ref().map(|(_, answer)| answer)
    }
}
