use super::{Action, AlertKind, Core, GREEN, RED, alert};

impl Core {
    // Each failed write reports itself, so only the first of a run alerts.
    pub(super) fn written(&mut self, result: Result<(), String>) -> Vec<Action> {
        let failing = result.is_err();
        if std::mem::replace(&mut self.writes_failing, failing) == failing {
            return vec![];
        }
        let card = match result {
            Err(err) => alert(
                format!(
                    "Cannot write to the database, so changes stay in memory and a restart \
                     loses them until a write works again. Check the free disk space and the \
                     permissions of hybridge.db. SQLite says `{err}`."
                ),
                RED,
            ),
            Ok(()) => alert(
                "Writing to the database works again. A change that failed to save is saved \
                 the next time it changes, and a restart before that loses it."
                    .into(),
                GREEN,
            ),
        };
        let kind = if failing {
            AlertKind::DatabaseFailing
        } else {
            AlertKind::DatabaseWorks
        };
        vec![Action::alert(kind, card)]
    }
}
