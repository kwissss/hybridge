use super::discord_text::OutsideText;
use super::log_entry::LogEntry;
use super::{Action, AlertKind, Core, GREEN, Mark, RED};

impl Core {
    // Each failed write reports itself, so only the first of a run alerts.
    pub(super) fn written(&mut self, result: Result<(), String>) -> Vec<Action> {
        let failing = result.is_err();
        if std::mem::replace(&mut self.writes_failing, failing) == failing {
            return vec![];
        }
        vec![match result {
            Err(err) => {
                let entry = LogEntry::new(Mark::Error, "Database not saving", RED)
                    .fact("Error", OutsideText::from(err))
                    .fact(
                        "Effect",
                        "Changes stay in memory, and a restart loses them until a write works again.",
                    )
                    .fact(
                        "What to do",
                        "Check the free disk space. Check the permissions of `hybridge.db`.",
                    );
                Action::alert(AlertKind::DatabaseFailing, entry)
            }
            Ok(()) => {
                let entry = LogEntry::new(Mark::Success, "Database saves again", GREEN).fact(
                    "Effect",
                    "A change that failed to save is saved the next time it changes. A restart before that loses it.",
                );
                Action::alert(AlertKind::DatabaseWorks, entry)
            }
        }]
    }
}
