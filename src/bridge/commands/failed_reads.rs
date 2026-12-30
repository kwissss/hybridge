use std::collections::HashMap;
use std::hash::Hash;
use std::time::{Duration, Instant};

// Any member can cause a read, so a failed one counts for a while. Short, so that a short outage of
// the API does not block an answer for long.
pub(super) const FAILURE_COUNTS: Duration = Duration::from_secs(60);

// The last failed read of each key, with its text. The lookups keep only a good answer.
pub(super) struct FailedReads<K>(HashMap<K, (Instant, String)>);

impl<K> Default for FailedReads<K> {
    fn default() -> Self {
        Self(HashMap::new())
    }
}

impl<K: Eq + Hash> FailedReads<K> {
    pub fn insert(&mut self, key: K, text: &str, now: Instant) {
        (self.0).retain(|_, (at, _)| now.duration_since(*at) < FAILURE_COUNTS);
        self.0.insert(key, (now, text.into()));
    }

    // The text of a failure that still counts.
    pub fn get(&self, key: &K, now: Instant) -> Option<&str> {
        let (at, text) = self.0.get(key)?;
        (now.duration_since(*at) < FAILURE_COUNTS).then_some(text)
    }
}
