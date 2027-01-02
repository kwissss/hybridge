use std::time::{Instant, SystemTime};

use super::calendar::date;
use super::cards::{GREEN, RED, unix};
use super::discord_text::OutsideText;
use super::log_entry::LogEntry;
use super::{Action, AlertKind, Core, Mark};

#[derive(Default)]
pub(super) struct Backups {
    // The day of the last backup since the start, such as 2026-12-24, also of one that failed, so
    // a full disk gets one try a day.
    last: Option<String>,
    // The time of the first failure in a row.
    failing_since: Option<SystemTime>,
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

    pub(super) fn backed_up(&mut self, result: Result<(), String>, now: Instant) -> Vec<Action> {
        let at = self.wall_time(now);
        let failing_since = &mut self.backups.failing_since;
        match (result, *failing_since) {
            (Err(err), None) => {
                *failing_since = Some(at);
                let entry = LogEntry::new(Mark::Error, "Database backup failed", RED)
                    .fact("Error", OutsideText::from(err))
                    .fact(
                        "What to do",
                        "Check the free disk space. Check the permissions of the backups folder.",
                    );
                vec![Action::alert(AlertKind::BackupFailed, entry)]
            }
            (Ok(()), Some(since)) => {
                *failing_since = None;
                let entry = LogEntry::new(Mark::Success, "Database backups work again", GREEN)
                    .fact("First failure", format!("<t:{}:f>", unix(since)));
                vec![Action::alert(AlertKind::BackupWorks, entry)]
            }
            _ => vec![],
        }
    }
}
