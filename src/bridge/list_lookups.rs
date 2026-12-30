// The lookups that need a list, for what a member names from it, such as a family of the bestiary, or
// for the names in the answer. The list is read when a member first asks, and again after a day.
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

type WithNames<T> = dyn FnOnce(Option<&T>) -> Lookup + Send;

// How a command uses the list.
enum Use<T> {
    // To find what the member typed.
    Find(String),
    // For names in the answer, which is good without them too.
    Names(Box<WithNames<T>>),
}

pub(super) struct ListLookups<T> {
    list: Cached<T>,
    waiting: Vec<(Use<T>, Invocation)>,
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
        self.list_step::<T>(Use::Find(typed.into()), invocation, now)
    }

    // Starts a lookup that gets the list, or None when no read of it worked yet.
    pub(super) fn look_up_with_list<T: List>(
        &mut self,
        lookup: impl FnOnce(Option<&T>) -> Lookup + Send + 'static,
        invocation: Invocation,
        now: Instant,
    ) -> Vec<Action> {
        // Without an API key, the lookup only gives a hint.
        if !self.settings.lookups() {
            return self.start_lookup(lookup(None), invocation, now);
        }
        self.list_step::<T>(Use::Names(Box::new(lookup)), invocation, now)
    }

    // Starts the lookup, or asks for the list that it still needs.
    fn list_step<T: List>(
        &mut self,
        list_use: Use<T>,
        invocation: Invocation,
        now: Instant,
    ) -> Vec<Action> {
        let lookups = T::lookups(self);
        if lookups.state(now) == State::Missing {
            lookups.waiting.push((list_use, invocation));
            return self.fetch(T::FETCH, now);
        }
        // The lists change rarely, so the old one still counts after a failed read.
        let lookup = match (list_use, lookups.value()) {
            (Use::Names(lookup), list) => Ok(lookup(list)),
            (Use::Find(_), None) => Err(unavailable(&T::FETCH)),
            (Use::Find(typed), Some(list)) => list.find(&typed).ok_or_else(|| T::NO_MATCH.into()),
        };
        let failure = match lookup {
            Ok(lookup) => return self.start_lookup(lookup, invocation, now),
            Err(failure) => failure,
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
            .flat_map(|(list_use, invocation)| self.list_step(list_use, invocation, now))
            .collect()
    }
}
