use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::Session;

// azalea has no read timeout, and its request to Mojang's session server has none either, so a
// login that stops halfway never ends by itself. A normal one takes at most about 14 seconds.
const LIMIT: Duration = Duration::from_secs(60);
pub(super) const NO_ANSWER: &str = "no answer within 60 seconds";

// The time limit of a try to get into the game.
#[derive(Default)]
pub(super) enum TryLimit {
    #[default]
    NoTry,
    Running(Instant),
    GivenUp,
}

impl TryLimit {
    pub(super) fn start(&mut self, now: Instant) {
        *self = Self::Running(now);
    }

    // The account got into the game, or the try failed.
    pub(super) fn end(&mut self) {
        *self = Self::NoTry;
    }

    // Whether the time of the try is up, which comes only once.
    pub(super) fn give_up(&mut self, now: Instant) -> bool {
        let up = matches!(self, Self::Running(start) if now.duration_since(*start) >= LIMIT);
        if up {
            *self = Self::GivenUp;
        }
        up
    }

    pub(super) fn given_up(&self) -> bool {
        matches!(self, Self::GivenUp)
    }
}

// Ends once the time of a try is up. The check holds the lock of the session, so the account does
// not get into the game while the bridge gives up.
pub(super) async fn no_answer(session: &Mutex<Session>) {
    loop {
        tokio::time::sleep(Duration::from_secs(1)).await;
        let given_up = session
            .lock()
            .expect("no handler panics while it holds the lock")
            .try_limit
            .give_up(Instant::now());
        if given_up {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::TryLimit;

    fn seconds(seconds: u64) -> Duration {
        Duration::from_secs(seconds)
    }

    #[test]
    fn a_try_without_an_answer_is_given_up_once_after_60_seconds() {
        let start = Instant::now();
        let mut limit = TryLimit::default();
        assert!(!limit.give_up(start + seconds(600)), "no try runs yet");
        limit.start(start);
        assert!(!limit.give_up(start + seconds(59)));
        assert!(!limit.given_up());
        assert!(limit.give_up(start + seconds(60)));
        assert!(limit.given_up());
        assert!(!limit.give_up(start + seconds(61)));
        assert!(limit.given_up());
    }

    #[test]
    fn a_try_that_ends_in_time_is_not_given_up() {
        let start = Instant::now();
        let mut limit = TryLimit::default();
        limit.start(start);
        limit.end();
        assert!(!limit.give_up(start + seconds(600)));
        assert!(!limit.given_up());
        limit.start(start + seconds(600));
        assert!(limit.give_up(start + seconds(660)));
    }

    #[test]
    fn a_try_after_a_failed_one_gets_the_full_time_again() {
        let start = Instant::now();
        let mut limit = TryLimit::default();
        limit.start(start);
        limit.end();
        limit.start(start + seconds(50));
        assert!(!limit.give_up(start + seconds(109)));
        assert!(limit.give_up(start + seconds(110)));
    }
}
