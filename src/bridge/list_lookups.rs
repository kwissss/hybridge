// The lookups of what a member names from a list, such as a family of the bestiary. The list is
// read when a member first asks, and again after a day.
use std::time::{Duration, Instant};

use super::cached::{Cached, State};
use super::commands::Invocation;
use super::fetches::unavailable;
use super::lookup_answers::{Lookup, NO_API_KEY};
use super::{Action, CommandAnswer, Core, Fetch};

const LIST_COUNTS: Duration = Duration::from_secs(86_400);

pub(super) trait List: Sized + 'static {
    const FETCH: Fetch;
    const NO_MATCH: &'static str;

    // None for a body that holds no row, which counts as a failed read.
    fn of(body: &str) -> Option<Self>;

    fn find(&self, typed: &str) -> Option<Lookup>;

    fn lookups(core: &mut Core) -> &mut ListLookups<Self>;
}

pub(super) struct ListLookups<T> {
    list: Cached<T>,
    // With what the member typed.
    waiting: Vec<(String, Invocation)>,
}

impl<T> Default for ListLookups<T> {
    fn default() -> Self {
        Self {
            list: Cached::default(),
            waiting: Vec::new(),
        }
    }
}

impl<T> ListLookups<T> {
    pub fn state(&self, now: Instant) -> State {
        self.list.state(LIST_COUNTS, now)
    }

    // The list of the last good read, however old it is.
    pub fn value(&self) -> Option<&T> {
        self.list.value()
    }
}

impl Core {
    pub(super) fn ask_list<T: List>(
        &mut self,
        typed: &str,
        invocation: Invocation,
        now: Instant,
    ) -> Vec<Action> {
        // Without an API key the list helps nobody.
        if !self.settings.lookups() {
            let answer = CommandAnswer::in_game(NO_API_KEY.into());
            return self.answer(invocation.requester, answer);
        }
        self.list_step::<T>(typed.into(), invocation, now)
    }

    // Starts the lookup, or asks for the list that it still needs.
    fn list_step<T: List>(
        &mut self,
        typed: String,
        invocation: Invocation,
        now: Instant,
    ) -> Vec<Action> {
        let lookups = T::lookups(self);
        if lookups.state(now) == State::Missing {
            lookups.waiting.push((typed, invocation));
            return self.fetch(T::FETCH, now);
        }
        // The lists change rarely, so the old one still counts after a failed read.
        let failure = match lookups.value() {
            None => unavailable(&T::FETCH),
            Some(list) => match list.find(&typed) {
                Some(lookup) => return self.start_lookup(lookup, invocation, now),
                None => T::NO_MATCH.into(),
            },
        };
        self.answer(invocation.requester, CommandAnswer::in_game(failure))
    }

    pub(super) fn list_fetched<T: List>(
        &mut self,
        body: Option<&str>,
        now: Instant,
    ) -> Vec<Action> {
        let lookups = T::lookups(self);
        lookups.list.store(body.and_then(T::of), now);
        let waiting = std::mem::take(&mut lookups.waiting);
        (waiting.into_iter())
            .flat_map(|(typed, invocation)| self.list_step::<T>(typed, invocation, now))
            .collect()
    }
}
