use std::time::SystemTime;

use super::cards::RED;
use super::discord_text::OutsideText;
use super::log_entry::LogEntry;
use super::{Action, AlertKind, Core, Fetch, Mark, PlayerUuid, ProfileId};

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
        let (kind, entry) = match news {
            PlayerHistoryNews::Off(err) => (
                AlertKind::PlayerHistoryOff,
                LogEntry::new(Mark::Error, "Player history off", RED)
                    .fact("Error", OutsideText::from(err))
                    .fact(
                        "Effect",
                        "The player history is off until the next start. Everything else works.",
                    ),
            ),
            PlayerHistoryNews::NothingDeleted => (
                AlertKind::PlayerHistoryGrows,
                LogEntry::new(Mark::Warning, "Player history keeps too much", RED)
                    .fact(
                        "Effect",
                        "The player history holds more than 30 days, and \
                         `HYBRIDGE__PLAYER_HISTORY__KEEP` is not set, so Hybridge deletes nothing of it.",
                    )
                    .fact(
                        "What to do",
                        "Set the variable to `7d` to delete the old data, or to `forever` to keep it.",
                    ),
            ),
            PlayerHistoryNews::OldestDeleted => (
                AlertKind::PlayerHistoryShort,
                low_on_space(Mark::Warning, "so new data about players replaces the oldest"),
            ),
            PlayerHistoryNews::NothingStored => (
                AlertKind::PlayerHistoryShort,
                low_on_space(Mark::Error, "so Hybridge stores no new data about players"),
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
                    LogEntry::new(Mark::Error, "Player history not saving", RED)
                        .fact("Error", OutsideText::from(err))
                        .fact(
                            "Effect",
                            "New data about players is lost until a write works again.",
                        )
                        .fact(
                            "What to do",
                            "Check the free disk space. Check the permissions of `player-history.db`.",
                        ),
                )
            }
        };
        vec![Action::alert(kind, entry)]
    }
}

fn low_on_space(icon: Mark, effect: &str) -> LogEntry {
    LogEntry::new(icon, "Player history low on space", RED)
        .fact(
            "Effect",
            format!("The volume of Hybridge has less than 64 MiB free, {effect}."),
        )
        .fact("What to do", "Free some space, or make the volume larger.")
}
