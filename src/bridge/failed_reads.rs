use std::collections::HashMap;
use std::time::{Duration, Instant};

use super::fetches::Fetch;

// Any member can cause a read, so a failed one counts for a while. Short, so that a short outage of
// the API does not block an answer for long.
pub(super) const FAILURE_COUNTS: Duration = Duration::from_secs(60);

// When each read of the Hypixel API last failed.
#[derive(Default)]
pub(super) struct FailedReads(HashMap<Fetch, Instant>);

impl FailedReads {
    pub fn insert(&mut self, fetch: Fetch, now: Instant) {
        (self.0).retain(|_, at| now.duration_since(*at) < FAILURE_COUNTS);
        self.0.insert(fetch, now);
    }

    pub fn counts(&self, fetch: &Fetch, now: Instant) -> bool {
        (self.0.get(fetch)).is_some_and(|at| now.duration_since(*at) < FAILURE_COUNTS)
    }
}
