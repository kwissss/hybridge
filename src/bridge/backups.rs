use std::time::Instant;

use super::calendar::date;
use super::cards::{GREEN, RED, alert};
use super::{Action, AlertKind, Core};

#[derive(Default)]
pub(super) struct Backups {
    // The day of the last backup since the start, such as 2026-12-24, also of one that failed, so
    // a full disk gets one try a day.
    last: Option<String>,
    failing: bool,
}

impl Core {
    pub(super) fn backup_tick(&mut self, now: Instant) -> Option<Action> {
        let keep = self.settings.backups();
        if keep == 0 {
            return None;
        }
        let (year, month, day) = date(self.wall_time(now));
        let today = format!("{year}-{month:02}-{day:02}");
        // Not a later day only: a clock that was ahead would stop the backups until that day.
        if self.backups.last.as_ref() == Some(&today) {
            return None;
        }
        self.backups.last = Some(today.clone());
        Some(Action::BackUp { day: today, keep })
    }

    pub(super) fn backed_up(&mut self, result: Result<(), String>) -> Vec<Action> {
        let failing = result.is_err();
        if std::mem::replace(&mut self.backups.failing, failing) == failing {
            return vec![];
        }
        vec![match result {
            Err(err) => Action::alert(
                AlertKind::BackupFailed,
                alert(
                    format!(
                        "Today's backup of the database failed with `{err}`. Check the free disk \
                         space and the permissions of the backups folder."
                    ),
                    RED,
                ),
            ),
            Ok(()) => Action::alert(
                AlertKind::BackupWorks,
                alert("Backups of the database work again.".into(), GREEN),
            ),
        }]
    }
}
