use std::fs::{self, DirBuilder, File};
use std::io::ErrorKind;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};

use tracing::warn;

use super::Store;
use super::migration::copy;
use crate::telemetry;

fn file_name(day: &str) -> String {
    format!("hybridge-{day}.db")
}

// The day in the name of a scheduled backup. Another file in the folder, such as a copy that the
// operator made, has none, so the bridge never deletes it.
fn day_of(name: &str) -> Option<&str> {
    let day = name.strip_prefix("hybridge-")?.strip_suffix(".db")?;
    let is_day = day.len() == 10
        && (day.bytes().enumerate()).all(|(place, byte)| match place {
            4 | 7 => byte == b'-',
            _ => byte.is_ascii_digit(),
        });
    is_day.then_some(day)
}

// The days of the scheduled backups, oldest first.
fn days(folder: &Path) -> std::io::Result<Vec<String>> {
    let mut days = Vec::new();
    for entry in fs::read_dir(folder)? {
        let name = entry?.file_name();
        days.extend(name.to_str().and_then(day_of).map(String::from));
    }
    days.sort();
    Ok(days)
}

impl Store {
    pub fn back_up(
        &self,
        day: &str,
        keep: u32,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        self.write_backup(day)
            .and_then(|()| Ok(self.delete_old_backups(day, keep)?))
            .inspect_err(|err| {
                telemetry::warn_failed!(err, day, "cannot back up the database");
                telemetry::failed_backup();
            })
    }

    // The backup gets its name once it is whole, so a crash leaves no broken file that counts as a
    // backup. The next backup replaces the partial file.
    fn write_backup(&self, day: &str) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&self.backups)?;
        let partial = self.backups.join("partial.db");
        let written = copy(&self.connection(), &partial).and_then(|()| {
            // VACUUM INTO does not sync the file that it writes.
            File::open(&partial)?.sync_all()?;
            Ok(fs::rename(&partial, self.backups.join(file_name(day)))?)
        });
        if written.is_err() {
            // On a full disk, the partial file would take the last free space.
            let _ = fs::remove_file(&partial);
        }
        written
    }

    // The new backup always stays, also beside backups of later days, which a clock that was ahead
    // left behind.
    fn delete_old_backups(&self, new: &str, keep: u32) -> std::io::Result<()> {
        let mut others = days(&self.backups)?;
        others.retain(|day| day != new);
        let kept = usize::try_from(keep).unwrap_or(usize::MAX);
        let beyond = (others.len() + 1).saturating_sub(kept);
        for day in others.iter().take(beyond) {
            fs::remove_file(self.backups.join(file_name(day)))?;
        }
        Ok(())
    }

    // An unreadable folder does not stop the start. The backup that is then due fails too, and
    // its alert tells the admins.
    pub(super) fn last_backup(&self) -> Option<String> {
        match days(&self.backups) {
            Ok(mut days) => days.pop(),
            Err(err) if err.kind() == ErrorKind::NotFound => None,
            Err(err) => {
                warn!(error = %err, "cannot list the backups of the database");
                None
            }
        }
    }
}

// The folder of the scheduled backups is beside the database.
pub(super) fn folder(database: &Path) -> PathBuf {
    database.with_file_name("backups")
}
