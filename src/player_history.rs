// player-history.db. It has one record for each state of a player that a request found, with the
// first and the last time that Hypixel gave it, and the networths that the bridge calculated.
use std::iter::from_fn;
use std::path::Path;
use std::time::{Duration, SystemTime};

use rusqlite::{Connection, ErrorCode, InterruptHandle, OptionalExtension, Transaction, params};
use serde_json::Value;

use crate::bridge::{
    GainQuestion, NetworthTotal, Numbers, PLAYER_TTL, PlayerHistoryEntry, PlayerHistoryNews,
    PlayerRecord, PlayerUuid, Records, player_records,
};
use crate::config::{PlayerHistoryKeep, Setting, Source};
use crate::sqlite::{self, NotOurs, unix};
use crate::telemetry;

mod room;
mod schema;
mod worker;

use room::Room;
use schema::MIGRATIONS;
pub use worker::{Job, Worker, spawn};

pub const FILE: &str = "/config/player-history.db";

// "HYPH" in ASCII, which the first entry of the schema sets.
const APPLICATION_ID: i64 = 0x4859_5048;

const DAY: Duration = Duration::from_secs(86_400);
// A file that covers more than this was kept with the variable set.
const LONG: Duration = Duration::from_secs(30 * 86_400);
const ZSTD_LEVEL: i32 = 3;
// 400 KB. SQLite needs about as much free space for the journal of a step as the step frees.
const VACUUM_PAGES: u32 = 100;

// Reads as a sentence after "The player history is off until the next start:".
#[derive(Debug)]
pub enum OpenError {
    NotOurs(NotOurs),
    Damaged(rusqlite::Error),
    Sqlite(rusqlite::Error),
    File(std::io::Error),
}

impl std::fmt::Display for OpenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OpenError::NotOurs(why) => f.write_str(&why.text("player-history.db")),
            OpenError::Damaged(err) => write!(
                f,
                "player-history.db is damaged. SQLite says `{err}`. Move it away and restart, and \
                 Hybridge makes a new one"
            ),
            OpenError::Sqlite(err) => write!(
                f,
                "cannot open player-history.db. SQLite says `{err}`. Check the free disk space and \
                 the permissions of the file, then restart"
            ),
            OpenError::File(err) => write!(
                f,
                "cannot open player-history.db. The system says `{err}`. Check the permissions of \
                 the file, then restart"
            ),
        }
    }
}

impl From<rusqlite::Error> for OpenError {
    fn from(err: rusqlite::Error) -> Self {
        match err.sqlite_error_code() {
            Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase) => OpenError::Damaged(err),
            _ => OpenError::Sqlite(err),
        }
    }
}

impl From<NotOurs> for OpenError {
    fn from(why: NotOurs) -> Self {
        OpenError::NotOurs(why)
    }
}

#[derive(Debug)]
pub struct PlayerHistory {
    connection: Connection,
    keep: PlayerHistoryKeep,
    // The variable is not set, and the file covers so much time that it may have been lost. Nothing
    // is deleted then.
    pub variable_missing: bool,
    // What the last write did because the volume is nearly full.
    pub short_of_room: Option<PlayerHistoryNews>,
}

impl PlayerHistory {
    // No integrity_check, because the file can be large. An error leaves the data as it was. The
    // handle comes ahead of the first statement, so that a stop can end each one.
    pub fn open(
        path: &Path,
        keep: &Setting<PlayerHistoryKeep>,
        now: SystemTime,
        connected: impl FnOnce(InterruptHandle),
    ) -> Result<Self, OpenError> {
        sqlite::private_file(path).map_err(OpenError::File)?;
        let mut connection = Connection::open(path)?;
        connected(connection.get_interrupt_handle());
        let found = sqlite::version::<OpenError>(&connection, APPLICATION_ID, MIGRATIONS)?;
        if found == 0 {
            // SQLite ignores it after the first write to the file.
            connection.pragma_update(None, "auto_vacuum", "INCREMENTAL")?;
        }
        sqlite::run_pending(&mut connection, MIGRATIONS, found)?;

        let variable_missing = keep.source == Source::Default && covers_long(&connection)?;
        let keep = if variable_missing {
            PlayerHistoryKeep::Forever
        } else {
            keep.value
        };
        let transaction = connection.transaction()?;
        delete_old(&transaction, keep, now)?;
        transaction.commit()?;
        Ok(Self {
            connection,
            keep,
            variable_missing,
            short_of_room: None,
        })
    }

    // Gives the space of deleted rows back to the volume, in steps for as long as it `goes_on`. The
    // history works without it, so a failure is only a warning.
    pub fn give_space_back(&self, goes_on: impl Fn() -> bool) {
        if let Err(err) = give_space_back(&self.connection, goes_on)
            && !interrupted(&err)
        {
            telemetry::warn_failed!(err, "cannot give the space of the player history back");
        }
    }

    // None for an answer without data. A failed write keeps nothing of the entry. `free` is the free
    // space of the volume in bytes.
    pub fn write(
        &mut self,
        entry: &PlayerHistoryEntry,
        now: SystemTime,
        free: u64,
    ) -> Option<rusqlite::Result<()>> {
        Some(match entry {
            PlayerHistoryEntry::Answer { fetch, body, at } => {
                let records = player_records(fetch, body);
                if records.is_empty() {
                    return None;
                }
                let at = unix(*at);
                self.change(now, free, |transaction, room| {
                    let mut changed = Vec::new();
                    for record in &records {
                        if !renew_if_unchanged(transaction, record, at)? {
                            changed.push(record);
                        }
                    }
                    // Room comes from the records before `at`, so the unchanged ones of this answer
                    // have their new time by now.
                    (changed.into_iter())
                        .try_for_each(|record| write_record(transaction, record, at, room))
                })
            }
            PlayerHistoryEntry::Networth(total) => self.change(now, free, |transaction, _| {
                write_networth(transaction, total)
            }),
        })
    }

    // What the numbers of an answer were. It reads no more records once the answer does not wait. A
    // failed read logs a warning.
    pub fn earlier(
        &self,
        question: &GainQuestion,
        waits: impl Fn() -> bool,
    ) -> rusqlite::Result<Numbers> {
        let read = || {
            let mut statement = self.connection.prepare(
                "SELECT data FROM player_reads
                 WHERE kind = ?1 AND player IS ?2 AND profile IS ?3 AND last_at >= ?4
                 ORDER BY last_at, id",
            )?;
            let (kind, player, profile) = question.records.key();
            let profile = profile.map(|id| id.to_string());
            let mut records = statement.query_map(
                params![kind.as_str(), player, profile, unix(question.since)],
                |row| Ok(decompressed(&row.get::<_, Vec<u8>>(0)?)),
            )?;
            let mut numbers =
                question.earlier(from_fn(|| waits().then(|| records.next()).flatten()))?;
            if let Records::Networth { bank, museum, .. } = question.records {
                let total: Option<f64> = (self.connection)
                    .query_row(
                        "SELECT total FROM networths
                         WHERE player = ?1 AND profile = ?2 AND at >= ?3
                           AND bank = ?4 AND museum = ?5
                         ORDER BY at LIMIT 1",
                        params![player, profile, unix(question.since), bank, museum],
                        |row| row.get(0),
                    )
                    .optional()?;
                numbers.push(total.map(|total| total.round() as u64));
            }
            Ok(numbers)
        };
        read().inspect_err(|err| {
            if !interrupted(err) {
                telemetry::warn_failed!(err, "cannot read the player history");
            }
        })
    }

    fn change(
        &mut self,
        now: SystemTime,
        free: u64,
        write: impl FnOnce(&Transaction<'_>, &mut Room) -> rusqlite::Result<()>,
    ) -> rusqlite::Result<()> {
        let mut room = Room::new(self.keep, now, free);
        let transaction = self.connection.transaction();
        let written = transaction
            .and_then(|transaction| {
                write(&transaction, &mut room)?;
                delete_old(&transaction, self.keep, now)?;
                transaction.commit()
            })
            .inspect_err(|err| {
                if interrupted(err) {
                    return;
                }
                telemetry::warn_failed!(err, "cannot write to the player history");
                telemetry::failed_write("player history");
            });
        self.short_of_room = room.short.filter(|_| written.is_ok());
        written
    }
}

// Only a stop interrupts, and it logs a warning of its own.
fn interrupted(err: &rusqlite::Error) -> bool {
    err.sqlite_error_code() == Some(ErrorCode::OperationInterrupted)
}

fn covers_long(connection: &Connection) -> rusqlite::Result<bool> {
    let (oldest, newest): (Option<i64>, Option<i64>) = connection.query_row(
        "SELECT min(oldest), max(newest) FROM (
             SELECT min(last_at) AS oldest, max(last_at) AS newest FROM player_reads
             UNION ALL SELECT min(at), max(at) FROM networths
         )",
        [],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    let covered = newest.zip(oldest).map(|(newest, oldest)| newest - oldest);
    Ok(covered.is_some_and(|seconds| seconds > seconds_of(LONG)))
}

fn seconds_of(time: Duration) -> i64 {
    i64::try_from(time.as_secs()).unwrap_or(i64::MAX)
}

// A row stays for as long as an answer from memory can still be compared with it.
fn delete_old(
    transaction: &Transaction<'_>,
    keep: PlayerHistoryKeep,
    now: SystemTime,
) -> rusqlite::Result<()> {
    let PlayerHistoryKeep::Days(days) = keep else {
        return Ok(());
    };
    let oldest = unix(now) - seconds_of(DAY * days + PLAYER_TTL);
    transaction.execute("DELETE FROM player_reads WHERE last_at < ?1", [oldest])?;
    transaction.execute("DELETE FROM networths WHERE at < ?1", [oldest])?;
    Ok(())
}

// SQLite frees one page for each row that it gives, so the query runs to its end.
fn give_space_back(connection: &Connection, goes_on: impl Fn() -> bool) -> rusqlite::Result<()> {
    let mut before = i64::MAX;
    while goes_on() {
        // A file that somebody made anew from a dump gives no pages back.
        let left = free_pages(connection)?;
        if left == 0 || left == before {
            break;
        }
        before = left;
        let mut statement =
            connection.prepare(&format!("PRAGMA incremental_vacuum({VACUUM_PAGES})"))?;
        let mut pages = statement.query([])?;
        while pages.next()?.is_some() {}
    }
    Ok(())
}

// The pages that deleted rows left in the file. SQLite fills them before the file grows.
fn free_pages(connection: &Connection) -> rusqlite::Result<i64> {
    connection.query_row("PRAGMA freelist_count", [], |row| row.get(0))
}

// Gives the newest record its new time when nothing changed since.
fn renew_if_unchanged(
    transaction: &Transaction<'_>,
    record: &PlayerRecord,
    at: i64,
) -> rusqlite::Result<bool> {
    let (kind, player, profile) = key(record);
    let newest = transaction
        .query_row(
            "SELECT id, data FROM player_reads
             WHERE kind = ?1 AND profile IS ?2 AND player IS ?3
             ORDER BY last_at DESC, id DESC LIMIT 1",
            params![kind, profile, player],
            |row| Ok((row.get::<_, i64>(0)?, row.get::<_, Vec<u8>>(1)?)),
        )
        .optional()?;
    if let Some((id, kept)) = newest
        && same_json(&kept, &record.data)
    {
        transaction.execute(
            "UPDATE player_reads SET last_at = ?2 WHERE id = ?1",
            [id, at],
        )?;
        return Ok(true);
    }
    Ok(false)
}

fn write_record(
    transaction: &Transaction<'_>,
    record: &PlayerRecord,
    at: i64,
    room: &mut Room,
) -> rusqlite::Result<()> {
    let (kind, player, profile) = key(record);
    let data = compressed(&record.data);
    if room.make(transaction, data.len(), at)? {
        transaction.execute(
            "INSERT INTO player_reads (kind, player, profile, first_at, last_at, data)
             VALUES (?1, ?2, ?3, ?4, ?4, ?5)",
            params![kind, player, profile, at, data],
        )?;
    }
    Ok(())
}

fn key(record: &PlayerRecord) -> (&'static str, Option<PlayerUuid>, Option<String>) {
    let profile = record.profile.map(|id| id.to_string());
    (record.kind.as_str(), record.player, profile)
}

// Two texts of the same data can have their keys in another order. Both sides are texts, because a
// float of a parsed answer can change in its last digit when it is written and read again.
fn same_json(kept: &[u8], new: &str) -> bool {
    let Ok(kept) = zstd::decode_all(kept) else {
        return false;
    };
    kept == new.as_bytes()
        || (serde_json::from_slice::<Value>(&kept).ok())
            .zip(serde_json::from_str::<Value>(new).ok())
            .is_some_and(|(kept, new)| kept == new)
}

fn compressed(data: &str) -> Vec<u8> {
    zstd::encode_all(data.as_bytes(), ZSTD_LEVEL).expect("writing to a Vec does not fail")
}

// Empty for a record that cannot be read, which then has no number.
fn decompressed(data: &[u8]) -> String {
    (zstd::decode_all(data).ok())
        .and_then(|data| String::from_utf8(data).ok())
        .unwrap_or_default()
}

// The first total of the same data stays, so a gain also counts what the item prices moved since. A
// later one takes its place only when it counts a part that the first one lacks.
//
// It takes about 200 bytes, so it needs no room of its own on a nearly full volume.
fn write_networth(transaction: &Transaction<'_>, total: &NetworthTotal) -> rusqlite::Result<()> {
    transaction.execute(
        "INSERT INTO networths (player, profile, at, total, bank, museum)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT DO UPDATE
         SET total = excluded.total, bank = excluded.bank, museum = excluded.museum
         WHERE excluded.bank > bank OR excluded.museum > museum",
        params![
            total.player,
            total.profile.to_string(),
            unix(total.at),
            total.total,
            total.bank,
            total.museum
        ],
    )?;
    Ok(())
}

#[cfg(test)]
mod keep_tests;
#[cfg(test)]
mod room_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod worker_tests;
