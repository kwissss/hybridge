// What the two SQLite files of the bridge share: hybridge.db and player-history.db.
use std::fs::{OpenOptions, Permissions};
use std::io;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;
use std::time::SystemTime;

use rusqlite::Connection;
use tracing::warn;

use crate::bridge;

// Makes the file when it is missing. Only the bridge user may read it, and SQLite gives its journal
// the same mode. The mode applies only to a new file, so a file restored or copied in with a wider
// mode is narrowed.
pub fn private_file(path: &Path) -> io::Result<()> {
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(path)?;
    let mode = file.metadata()?.permissions().mode();
    // The mask covers setuid, setgid, the sticky bit, the owner's execute bit, and any access of
    // the group and others.
    if mode & 0o7177 != 0
        && let Err(err) = file.set_permissions(Permissions::from_mode(0o600))
    {
        warn!(
            error = %err,
            file = %path.display(),
            "cannot make the database readable by its owner only"
        );
    }
    Ok(())
}

// A file that this version of the bridge must not change.
#[derive(Debug)]
pub enum NotOurs {
    Newer { found: usize, known: usize },
    Foreign(i64),
}

impl NotOurs {
    pub fn text(&self, file: &str) -> String {
        match self {
            NotOurs::Newer { found, known } => format!(
                "{file} has schema version {found}, but this Hybridge knows only up to {known}, so \
                 start the newer Hybridge that wrote it"
            ),
            NotOurs::Foreign(found) => format!(
                "{file} belongs to another program, whose application ID is {found}. Move it away \
                 and restart, and Hybridge makes a new one"
            ),
        }
    }
}

// The number of entries that the file ran. A new file has 0 for it and for the application ID.
pub fn version<E: From<rusqlite::Error> + From<NotOurs>>(
    connection: &Connection,
    application_id: i64,
    migrations: &[&str],
) -> Result<usize, E> {
    let id = connection.query_row("PRAGMA application_id", [], |row| row.get(0))?;
    if id != 0 && id != application_id {
        return Err(NotOurs::Foreign(id).into());
    }
    let found: i64 = connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    let found = usize::try_from(found).unwrap_or(usize::MAX);
    let known = migrations.len();
    if found > known {
        return Err(NotOurs::Newer { found, known }.into());
    }
    Ok(found)
}

// One transaction for all pending entries: a failed entry leaves the version that the previous
// release knows, so that release still starts on the file.
pub fn run_pending(
    connection: &mut Connection,
    migrations: &[&str],
    found: usize,
) -> rusqlite::Result<()> {
    let transaction = connection.transaction()?;
    for (applied, migration) in migrations.iter().enumerate().skip(found) {
        transaction.execute_batch(migration)?;
        transaction.pragma_update(
            None,
            "user_version",
            i64::try_from(applied + 1).unwrap_or(i64::MAX),
        )?;
    }
    transaction.commit()
}

// The bytes that the volume of a file has left for the bridge.
pub fn free_space(path: &Path) -> io::Result<u64> {
    let volume = rustix::fs::statvfs(path)?;
    Ok(volume.f_bavail.saturating_mul(volume.f_frsize))
}

pub fn unix(time: SystemTime) -> i64 {
    i64::try_from(bridge::unix(time)).unwrap_or(i64::MAX)
}
