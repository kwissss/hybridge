use std::time::SystemTime;

use super::cards::{RED, YELLOW, alert};
use super::{Action, AlertKind, Core, Fetch, PlayerUuid, ProfileId};

// What the player history keeps of a request that somebody caused. Who asked is not in it.
#[derive(Debug, Clone, PartialEq)]
pub enum PlayerHistoryEntry {
    // Hypixel's answer, whole, because the trim takes time that the core does not have.
    Answer {
        fetch: Fetch,
        body: String,
        at: SystemTime,
    },
    Networth(NetworthTotal),
}

#[derive(Debug, Clone, PartialEq)]
pub struct NetworthTotal {
    pub player: PlayerUuid,
    pub profile: ProfileId,
    // The time of the data, not of the calculation.
    pub at: SystemTime,
    pub total: f64,
    // Whether the total counts each of these. One that is hidden or that could not be read is not
    // in it.
    pub bank: bool,
    pub museum: bool,
}

// What the worker of the player history tells the core.
#[derive(Debug, Clone, PartialEq)]
pub enum PlayerHistoryNews {
    // The file cannot be used, so the history is off until the next start.
    Off(String),
    // The file holds more than 30 days, and no variable says how long to keep them.
    NothingDeleted,
    // The volume is nearly full, so new data took the place of the oldest.
    OldestDeleted,
    // The volume is nearly full, so new data was not stored.
    NothingStored,
    // The outcome of a write: each failure, and the first success after one.
    Written(Result<(), String>),
}

impl Core {
    pub(super) fn player_history_news(&mut self, news: PlayerHistoryNews) -> Vec<Action> {
        let (kind, text, color) = match news {
            PlayerHistoryNews::Off(err) => (
                AlertKind::PlayerHistoryOff,
                format!(
                    "The player history is off until the next start: {err}. Everything else works."
                ),
                RED,
            ),
            PlayerHistoryNews::NothingDeleted => (
                AlertKind::PlayerHistoryGrows,
                "The player history holds more than 30 days, and \
                 `HYBRIDGE__PLAYER_HISTORY__KEEP` is not set, so Hybridge deletes nothing of it. \
                 Set the variable to `7d` to delete the old data, or to `forever` to keep it."
                    .into(),
                YELLOW,
            ),
            PlayerHistoryNews::OldestDeleted => (
                AlertKind::PlayerHistoryShort,
                "The volume of Hybridge has less than 64 MiB free, so new data about players \
                 replaces the oldest. The player history then covers less time than it should. \
                 Free some space or make the volume larger."
                    .into(),
                YELLOW,
            ),
            PlayerHistoryNews::NothingStored => (
                AlertKind::PlayerHistoryShort,
                "The volume of Hybridge has less than 64 MiB free, so Hybridge stores no new data \
                 about players. Free some space or make the volume larger."
                    .into(),
                RED,
            ),
            PlayerHistoryNews::Written(result) => {
                let failed_before =
                    std::mem::replace(&mut self.player_history_failing, result.is_err());
                let Err(err) = result else {
                    return vec![];
                };
                if failed_before {
                    return vec![];
                }
                (
                    AlertKind::PlayerHistoryFailing,
                    format!(
                        "Cannot save to the player history, so new data about players is lost \
                         until a write works again. Check the free disk space and the \
                         permissions of player-history.db. SQLite says `{err}`."
                    ),
                    RED,
                )
            }
        };
        vec![Action::alert(kind, alert(text, color))]
    }
}
