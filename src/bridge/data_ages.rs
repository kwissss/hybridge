// How old the data from Hypixel in an answer is. Data that stands in for a failed read says so in
// the game too.
use std::time::{Duration, Instant, SystemTime};

use super::Core;
use super::guild_data::GuildDataState;
use super::questions::{Failed, PlayerRead};

// An answer shows the time of its data from this age on.
pub(super) const OLD_READ: Duration = Duration::from_secs(5 * 60);

// When Hypixel gave the data of an answer.
#[derive(Clone, Copy)]
pub(super) struct DataTime {
    pub at: Instant,
    stands_in: bool,
}

impl DataTime {
    // None for data that stands in for a failed read.
    pub fn new_read(self) -> Option<Instant> {
        (!self.stands_in).then_some(self.at)
    }

    // Of an answer that also shows the other data, which is as old as its oldest data.
    pub fn with(self, other: Option<Self>) -> Self {
        other.map_or(self, |other| self.older(other))
    }

    // Of an answer with the data of both.
    pub fn older(self, other: Self) -> Self {
        Self {
            at: self.at.min(other.at),
            stands_in: self.stands_in || other.stands_in,
        }
    }
}

impl From<Instant> for DataTime {
    fn from(at: Instant) -> Self {
        let stands_in = false;
        Self { at, stands_in }
    }
}

// For a stat command, which shows the last good answer after a failed read. A feature that acts on
// the data takes the read as it is.
pub(super) fn or_old<T>(read: &PlayerRead<T>) -> Result<(&T, DataTime), &str> {
    let (read, stands_in) = match read {
        Ok(read) => (read, false),
        Err(Failed { old, text }) => (old.as_ref().ok_or(text.as_str())?, true),
    };
    let at = read.at;
    Ok((&read.found, DataTime { at, stands_in }))
}

// The age that an answer shows.
#[derive(Clone, Copy)]
pub struct DataAge {
    pub(super) read_at: SystemTime,
    // Only of data that stands in for a failed read.
    old_hours: Option<u64>,
}

impl DataAge {
    pub(super) fn stands_in(&self) -> bool {
        self.old_hours.is_some()
    }

    // What the line in the game ends with.
    pub(super) fn ending(&self) -> String {
        (self.old_hours).map_or_else(String::new, |hours| format!(" ({hours}h old)"))
    }
}

impl Core {
    // None while the data is fresh, because the time of the message says it then.
    pub(super) fn data_age(&self, time: impl Into<DataTime>, now: Instant) -> Option<DataAge> {
        let DataTime { at, stands_in } = time.into();
        let age = now - at;
        (age >= OLD_READ).then(|| DataAge {
            read_at: self.wall_time(at),
            // A networth can end a moment after its data is a day old.
            old_hours: stands_in.then(|| (age.as_secs() / 3600).min(23)),
        })
    }

    // The age of the kept guild data. It has no limit of its own.
    pub(super) fn guild_data_age(&self, state: GuildDataState, now: Instant) -> Option<DataAge> {
        let read = self.guild_data.last()?;
        let hours = (now - read.at).as_secs() / 3600;
        let stands_in = matches!(state, GuildDataState::Old(_));
        Some(DataAge {
            old_hours: (stands_in && hours > 0).then_some(hours),
            ..self.data_age(read.at, now)?
        })
    }
}
