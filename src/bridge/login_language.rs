use std::time::{Duration, Instant};

use super::Core;
use super::send_queue::{LineId, SendQueue};

// In another language, Hypixel translates the lobby, also the menu with Private Message Privacy. The
// header of the tab list shows the language.
const ENGLISH_HEADER: &str = "You are playing on MC.HYPIXEL.NET";
// Hypixel changes the language only outside Limbo.
const SET_ENGLISH: &str = "language english";

// Measured live: the header comes within about 0.1 s.
const HEADER_WAIT: Duration = Duration::from_secs(1);

// The start of each login: the wait for the header, and the lines that go out before all others.
#[derive(Default)]
pub(super) struct LoginLanguage {
    // No line goes out before it, unless the header comes.
    until: Option<Instant>,
    // The lines of the last login, which can still wait in the send queue.
    lines: Vec<LineId>,
}

impl LoginLanguage {
    pub(super) fn logged_in(&mut self, now: Instant) {
        self.until = Some(now + HEADER_WAIT);
    }

    pub(super) fn waits(&self) -> bool {
        self.until.is_some()
    }

    // Whether a line of the login did not go out yet.
    pub(super) fn goes_on(&self, queue: &SendQueue) -> bool {
        self.waits() || self.lines.iter().any(|&line| queue.has(line))
    }

    pub(super) fn disconnected(&mut self, queue: &mut SendQueue) {
        self.until = None;
        for line in self.lines.drain(..) {
            queue.remove(line);
        }
    }
}

impl Core {
    pub(super) fn tab_header(&mut self, header: &str) {
        let header = header.trim();
        if self.login_language.waits() && !header.is_empty() {
            self.end_login_wait(header != ENGLISH_HEADER);
        }
    }

    pub(super) fn login_language_tick(&mut self, now: Instant) {
        if self.login_language.until.is_some_and(|until| now >= until) {
            self.end_login_wait(false);
        }
    }

    fn end_login_wait(&mut self, set_english: bool) {
        self.login_language.until = None;
        // Each one goes first, so the last one pushed leads.
        let limbo = self.send_to_limbo();
        let language = set_english.then(|| self.send_queue.push_fixed_first(SET_ENGLISH));
        self.login_language.lines = language.into_iter().chain([limbo]).collect();
    }
}
