use std::fs::OpenOptions;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use rusqlite::{Connection, ErrorCode};
use tracing::{info, warn};

use super::{DATABASE, MIGRATIONS};

#[derive(Debug)]
pub enum OpenError {
    Newer {
        found: usize,
        known: usize,
    },
    Backup {
        version: usize,
        err: Box<dyn std::error::Error + Send + Sync>,
    },
    Foreign(i64),
    Damaged(String),
    Sqlite(rusqlite::Error),
    File(std::io::Error),
}

impl std::fmt::Display for OpenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OpenError::Newer { found, known } => write!(
                f,
                "{DATABASE} has schema version {found}, but this Hybridge knows only up to \
                 {known}, so start the newer Hybridge that wrote it"
            ),
            OpenError::Backup { version, err } => write!(
                f,
                "cannot copy {DATABASE} to {DATABASE}.v{version}.bak before its schema changes, \
                 so Hybridge did not change it: {err}"
            ),
            OpenError::Foreign(found) => write!(
                f,
                "{DATABASE} belongs to another program, whose application ID is {found}. Move it \
                 away, and Hybridge makes a new one"
            ),
            OpenError::Damaged(found) => write!(
                f,
                "{DATABASE} is damaged: {found}. Restore it from a backup"
            ),
            OpenError::Sqlite(err) => write!(f, "cannot open {DATABASE}: {err}"),
            OpenError::File(err) => write!(f, "cannot create {DATABASE}: {err}"),
        }
    }
}

impl std::error::Error for OpenError {}

impl From<rusqlite::Error> for OpenError {
    fn from(err: rusqlite::Error) -> Self {
        OpenError::Sqlite(err)
    }
}

// "HYBR" in ASCII, which the starting schema sets. A new file has 0.
const APPLICATION_ID: i64 = 0x4859_4252;

pub(super) fn migrate(connection: &mut Connection, path: &Path) -> Result<(), OpenError> {
    let id: i64 = connection.query_row("PRAGMA application_id", [], |row| row.get(0))?;
    if id != 0 && id != APPLICATION_ID {
        return Err(OpenError::Foreign(id));
    }
    let found: usize = connection
        .query_row("PRAGMA user_version", [], |row| row.get::<_, i64>(0))
        .map(|version| usize::try_from(version).unwrap_or(usize::MAX))?;
    if found > MIGRATIONS.len() {
        return Err(OpenError::Newer {
            found,
            known: MIGRATIONS.len(),
        });
    }
    if found > 0 && found < MIGRATIONS.len() {
        back_up(connection, path, found)?;
    }
    // One transaction for all pending entries: a failed entry leaves the version that the
    // previous release knows, so that release still starts on the database.
    let transaction = connection.transaction()?;
    for (applied, migration) in MIGRATIONS.iter().enumerate().skip(found) {
        transaction.execute_batch(migration)?;
        transaction.pragma_update(
            None,
            "user_version",
            i64::try_from(applied + 1).unwrap_or(i64::MAX),
        )?;
    }
    transaction.commit()?;
    rewrite_if_due(connection);
    Ok(())
}

// secure_delete overwrites only what a migration deletes. The copies that earlier saves left in the
// pages that they freed go away only when SQLite writes the whole file again, which it refuses in the
// transaction of the migrations. So an entry that deletes stored rows creates the table
// file_rewrite_due, and the rewrite drops it, so a stop in between only delays the rewrite.
fn rewrite_if_due(connection: &Connection) {
    let rewritten = connection
        .table_exists(None, "file_rewrite_due")
        .and_then(|due| {
            if !due {
                return Ok(());
            }
            // SQLite copies the database into a temporary file, because the memory limit can be
            // smaller than the database. The copy goes into memory only where no folder for that file
            // is writable or has the room.
            if let Err(err) = connection.execute_batch("VACUUM") {
                info!(error = %err, "cannot rewrite the database through a temporary file, so its copy goes into memory");
                connection.execute_batch(
                    "PRAGMA temp_store = MEMORY;
                     VACUUM;
                     PRAGMA temp_store = DEFAULT;",
                )?;
            }
            // The checkpoint empties the WAL file of a database that an operator set to that mode.
            connection.execute_batch(
                "PRAGMA wal_checkpoint(TRUNCATE);
                 DROP TABLE file_rewrite_due;",
            )
        });
    if let Err(err) = rewritten {
        warn!(error = %err, "cannot rewrite the database without its deleted rows, so the next start tries again");
    }
}

// A copy from an earlier try at the same version is replaced. Unlike the scheduled backups, the
// bridge never deletes a copy.
fn back_up(connection: &Connection, path: &Path, version: usize) -> Result<(), OpenError> {
    let mut backup = path.as_os_str().to_owned();
    backup.push(format!(".v{version}.bak"));
    copy(connection, Path::new(&backup)).map_err(|err| OpenError::Backup { version, err })
}

// VACUUM INTO writes a consistent copy of a live database, but only into a missing or empty
// file. SQLite would create the file readable by all, so it gets the empty file with the
// database's mode.
pub(super) fn copy(
    connection: &Connection,
    to: &Path,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(to)?;
    connection.execute("VACUUM INTO ?1", [to.to_string_lossy()])?;
    Ok(())
}

// integrity_check, unlike quick_check, also finds an index whose entries no longer match its
// table, and a broken UNIQUE constraint. It takes milliseconds at the size of this database. It
// lists the damage it finds, or fails when the damage stops it. Another error, such as a file
// that is no database or a lock past the busy timeout, says nothing about damage.
pub(super) fn check(connection: &Connection) -> Result<(), OpenError> {
    let found = connection
        .prepare("PRAGMA integrity_check")
        .and_then(|mut statement| {
            statement
                .query_map([], |row| row.get(0))?
                .collect::<rusqlite::Result<Vec<String>>>()
        })
        .map_err(|err| match err.sqlite_error_code() {
            Some(ErrorCode::DatabaseCorrupt) => OpenError::Damaged(err.to_string()),
            _ => OpenError::Sqlite(err),
        })?;
    if found == ["ok"] {
        return Ok(());
    }
    Err(OpenError::Damaged(found.join("; ")))
}
