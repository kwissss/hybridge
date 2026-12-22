use std::fs::{self, DirBuilder, File};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};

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
        // The core does not know the backups of earlier runs, so it asks at each start.
        if self.backups.join(file_name(day)).is_file() {
            return Ok(());
        }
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

    // The new backup always stays. A clock that was ahead left the backups of later days behind, so
    // they go before the older ones, which are the real ones.
    fn delete_old_backups(&self, new: &str, keep: u32) -> std::io::Result<()> {
        let mut others = days(&self.backups)?;
        others.retain(|day| day != new);
        others.sort_by_key(|day| day.as_str() < new);
        let kept = usize::try_from(keep).unwrap_or(usize::MAX);
        let beyond = (others.len() + 1).saturating_sub(kept);
        for day in others.iter().take(beyond) {
            fs::remove_file(self.backups.join(file_name(day)))?;
        }
        Ok(())
    }
}

// The folder of the scheduled backups is beside the database.
pub(super) fn folder(database: &Path) -> PathBuf {
    database.with_file_name("backups")
}
