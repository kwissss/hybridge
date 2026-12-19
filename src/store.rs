use std::fs::OpenOptions;
use std::num::NonZeroU64;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OptionalExtension, ToSql, params};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tracing::warn;

use crate::bridge::{self, Change, Event, Kept, Part, PlayerUuid, Seen};
use crate::telemetry;

mod approvals;
mod bans;
mod departures;
mod inactivity;
mod join_dates;
mod limits;
mod links;
mod motd;
mod permissions;
mod player_names;
mod rank_rules;
mod skyblock_version;
mod waitlist;

pub const DATABASE: &str = "/config/hybridge.db";

// Each entry moves the schema one version up. An entry never changes after a release, and
// SQLite's user_version holds the number of entries applied.
const MIGRATIONS: &[&str] = &["
    CREATE TABLE microsoft_token (id INTEGER PRIMARY KEY CHECK (id = 1), token TEXT NOT NULL);
    CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
    CREATE TABLE history (
        id INTEGER PRIMARY KEY,
        at INTEGER NOT NULL,
        member INTEGER NOT NULL,
        setting TEXT NOT NULL,
        old TEXT,
        new TEXT
    );
    CREATE TABLE links (discord INTEGER PRIMARY KEY, uuid TEXT NOT NULL);
    CREATE TABLE link_notices (discord INTEGER PRIMARY KEY, uuid TEXT NOT NULL);
    CREATE TABLE link_refusals (uuid TEXT PRIMARY KEY, discord INTEGER NOT NULL, named TEXT);
    CREATE TABLE mutes (uuid TEXT PRIMARY KEY, until INTEGER NOT NULL);
    CREATE TABLE last_seen (uuid TEXT PRIMARY KEY, at INTEGER NOT NULL);
    CREATE TABLE bans (
        uuid TEXT PRIMARY KEY,
        reason TEXT NOT NULL,
        officer INTEGER NOT NULL,
        at INTEGER NOT NULL,
        until INTEGER
    );
    CREATE TABLE waitlist (place INTEGER PRIMARY KEY, member INTEGER NOT NULL);
    CREATE TABLE sign_up (
        id INTEGER PRIMARY KEY CHECK (id = 1),
        channel INTEGER NOT NULL,
        message INTEGER NOT NULL
    );
    CREATE TABLE offers (
        member INTEGER PRIMARY KEY,
        uuid TEXT NOT NULL,
        until INTEGER NOT NULL,
        dm_channel INTEGER,
        dm_message INTEGER
    );
    CREATE TABLE motd_schedule (
        id INTEGER PRIMARY KEY CHECK (id = 1),
        lines TEXT NOT NULL,
        start_at INTEGER NOT NULL,
        end_at INTEGER,
        officer INTEGER NOT NULL,
        previous TEXT
    );
    CREATE TABLE inactivity (
        member INTEGER PRIMARY KEY,
        reason TEXT NOT NULL,
        until INTEGER NOT NULL
    );
    CREATE TABLE limit_uses (officer INTEGER NOT NULL, action TEXT NOT NULL, at INTEGER NOT NULL);
    CREATE TABLE join_dates (uuid TEXT PRIMARY KEY, joined INTEGER NOT NULL, celebrated INTEGER);
    CREATE TABLE departures (
        uuid TEXT NOT NULL,
        at INTEGER NOT NULL,
        kicked INTEGER NOT NULL,
        officer INTEGER,
        kicker TEXT,
        reason TEXT
    );
    CREATE TABLE approvals (
        channel INTEGER NOT NULL,
        message INTEGER NOT NULL,
        officer INTEGER NOT NULL,
        command TEXT NOT NULL,
        player_uuid TEXT
    );
    CREATE TABLE player_names (uuid TEXT PRIMARY KEY, name TEXT NOT NULL, at INTEGER NOT NULL);
    CREATE TABLE role_permissions (role INTEGER NOT NULL UNIQUE, rank_ceiling TEXT);
    CREATE TABLE role_commands (
        role INTEGER NOT NULL,
        command TEXT NOT NULL,
        PRIMARY KEY (role, command)
    );
    CREATE TABLE given_join_roles (
        uuid TEXT NOT NULL,
        role INTEGER NOT NULL,
        PRIMARY KEY (uuid, role)
    );
    CREATE TABLE rank_rules (rank TEXT PRIMARY KEY COLLATE NOCASE, experience INTEGER, days INTEGER, level INTEGER);
    CREATE TABLE rank_run (id INTEGER PRIMARY KEY CHECK (id = 1), at INTEGER NOT NULL);
    CREATE TABLE invites (
        uuid TEXT PRIMARY KEY,
        officer INTEGER NOT NULL,
        rank TEXT,
        until INTEGER NOT NULL
    );
    CREATE TABLE skyblock_version (id INTEGER PRIMARY KEY CHECK (id = 1), version TEXT NOT NULL);
"];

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

#[derive(Clone)]
pub struct Store {
    connection: Arc<Mutex<Connection>>,
}

impl Store {
    pub fn open(path: &Path) -> Result<Self, OpenError> {
        // The database holds a refresh token, so only the bridge user may read it. SQLite
        // gives its journal the same mode.
        OpenOptions::new()
            .create(true)
            .append(true)
            .mode(0o600)
            .open(path)
            .map_err(OpenError::File)?;
        let mut connection = Connection::open(path)?;
        migrate(&mut connection, path)?;
        Ok(Self {
            connection: Arc::new(Mutex::new(connection)),
        })
    }

    fn connection(&self) -> MutexGuard<'_, Connection> {
        self.connection
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub fn microsoft_token(&self) -> Option<String> {
        self.connection()
            .query_row("SELECT token FROM microsoft_token", [], |row| row.get(0))
            .optional()
            .inspect_err(|err| warn!(error = %err, "cannot read the Microsoft token"))
            .ok()
            .flatten()
    }

    pub fn save_microsoft_token(&self, token: &str) {
        let _ = self.write("the Microsoft token", |transaction| {
            transaction.execute(
                "INSERT OR REPLACE INTO microsoft_token (id, token) VALUES (1, ?1)",
                [token],
            )?;
            Ok(())
        });
    }

    // A refresh that started before /logout must not bring the old account back, so the
    // refreshed token replaces only the token that it came from.
    pub fn replace_microsoft_token(&self, old: &str, new: &str) {
        let _ = self.write("the Microsoft token", |transaction| {
            transaction.execute(
                "UPDATE microsoft_token SET token = ?2 WHERE id = 1 AND token = ?1",
                [old, new],
            )?;
            Ok(())
        });
    }

    pub fn clear_microsoft_token(&self) {
        let _ = self.write("the Microsoft token", |transaction| {
            transaction.execute("DELETE FROM microsoft_token", [])?;
            Ok(())
        });
    }

    pub fn settings(&self) -> Vec<(String, String)> {
        self.rows(
            "settings",
            "SELECT key, value FROM settings ORDER BY key",
            [],
            |row| Ok(Some((row.get(0)?, row.get(1)?))),
        )
    }

    // The setting and its history row change together, so the history never misses a change.
    pub fn change_setting(&self, change: &Change) -> rusqlite::Result<()> {
        self.write("a setting", |transaction| {
            match &change.new {
                Some(value) => transaction.execute(
                    "INSERT OR REPLACE INTO settings (key, value) VALUES (?1, ?2)",
                    [&change.setting, value],
                )?,
                None => {
                    transaction.execute("DELETE FROM settings WHERE key = ?1", [&change.setting])?
                }
            };
            add_history(transaction, change)
        })
    }

    // A change of kept state, whose part saves on its own.
    pub fn record_change(&self, change: &Change) -> rusqlite::Result<()> {
        self.write("the change history", |transaction| {
            add_history(transaction, change)
        })
    }

    fn history(&self, limit: usize) -> Vec<Change> {
        self.rows(
            "the change history",
            "SELECT at, member, setting, old, new FROM history ORDER BY id DESC LIMIT ?1",
            [i64::try_from(limit).unwrap_or(i64::MAX)],
            |row| {
                let at = time(row.get(0)?);
                let (setting, old, new) = (row.get(2)?, row.get(3)?, row.get(4)?);
                Ok(discord_id(row.get(1)?).map(|member| Change {
                    at,
                    member,
                    setting,
                    old,
                    new,
                }))
            },
        )
    }

    fn last_seen(&self) -> Vec<Seen> {
        self.rows(
            "the last seen times",
            "SELECT uuid, at FROM last_seen ORDER BY rowid",
            [],
            |row| {
                let at = time(row.get(1)?);
                Ok(player_uuid(row.get(0)?).map(|uuid| Seen { uuid, at }))
            },
        )
    }

    fn save_last_seen(&self, rows: &[Seen]) -> rusqlite::Result<()> {
        self.write("the last seen times", |transaction| {
            transaction.execute("DELETE FROM last_seen", [])?;
            let mut insert = transaction
                .prepare("INSERT OR REPLACE INTO last_seen (uuid, at) VALUES (?1, ?2)")?;
            for seen in rows {
                insert.execute(params![seen.uuid, unix(seen.at)])?;
            }
            Ok(())
        })
    }

    // Mutes, waitlist offers, and invites count their time left from now.
    pub fn kept(&self, now: SystemTime) -> Kept {
        Kept {
            links: self.links(),
            link_notices: self.link_notices(),
            link_refusals: self.link_refusals(),
            mutes: self.mutes(now),
            last_seen: self.last_seen(),
            bans: self.bans(),
            waitlist: self.waitlist(now),
            motd_schedule: self.motd_schedule(),
            inactivity_notices: self.inactivity_notices(),
            limit_uses: self.limit_uses(),
            join_dates: self.join_dates(),
            departures: self.departures(),
            pending_approvals: self.pending_approvals(),
            player_names: self.player_names(),
            role_permissions: self.role_permissions(),
            given_join_roles: self.given_join_roles(),
            rank_rules: self.rank_rules(),
            last_rank_run: self.last_rank_run(),
            invites: self.invites(now),
            skyblock_version: self.skyblock_version(),
            history: self.history(5),
        }
    }

    pub fn save(&self, part: &Part, now: SystemTime) -> rusqlite::Result<()> {
        match part {
            Part::Links(links) => self.save_links(links),
            Part::LinkNotices(notices) => self.save_link_notices(notices),
            Part::LinkRefusals(refusals) => self.save_link_refusals(refusals),
            Part::Mutes(mutes) => self.save_mutes(mutes, now),
            Part::LastSeen(rows) => self.save_last_seen(rows),
            Part::Bans(bans) => self.save_bans(bans),
            Part::Waitlist(waitlist) => self.save_waitlist(waitlist, now),
            Part::MotdSchedule(schedule) => self.save_motd_schedule(schedule.as_ref()),
            Part::InactivityNotices(notices) => self.save_inactivity_notices(notices),
            Part::LimitUses(uses) => self.save_limit_uses(uses),
            Part::JoinDates(dates) => self.save_join_dates(dates),
            Part::Departures(departures) => self.save_departures(departures),
            Part::PendingApprovals(pending) => self.save_pending_approvals(pending),
            Part::PlayerNames(answers) => self.save_player_names(answers),
            Part::RolePermissions(rows) => self.save_role_permissions(rows),
            Part::GivenJoinRoles(given) => self.save_given_join_roles(given),
            Part::RankRules(rules) => self.save_rank_rules(rules),
            Part::LastRankRun(at) => self.save_last_rank_run(*at),
            Part::Invites(invites) => self.save_invites(invites, now),
            Part::SkyBlockVersion(version) => self.save_skyblock_version(version.as_deref()),
        }
    }

    // A failed read starts the bridge without that state instead of stopping it.
    fn rows<T>(
        &self,
        what: &str,
        sql: &str,
        params: impl rusqlite::Params,
        mut row: impl FnMut(&rusqlite::Row<'_>) -> rusqlite::Result<Option<T>>,
    ) -> Vec<T> {
        let connection = self.connection();
        let read = connection.prepare(sql).and_then(|mut statement| {
            statement
                .query_map(params, |found| row(found))?
                .filter_map(Result::transpose)
                .collect::<rusqlite::Result<Vec<T>>>()
        });
        read.unwrap_or_else(|err| {
            warn!(error = %err, what, "cannot read from the database");
            Vec::new()
        })
    }

    // A failed write keeps the old state whole, because each write is one transaction.
    fn write(
        &self,
        what: &'static str,
        change: impl FnOnce(&rusqlite::Transaction<'_>) -> rusqlite::Result<()>,
    ) -> rusqlite::Result<()> {
        let mut connection = self.connection();
        connection
            .transaction()
            .and_then(|transaction| {
                change(&transaction)?;
                transaction.commit()
            })
            .inspect_err(|err| {
                warn!(error = %err, what, "cannot write to the database");
                telemetry::failed_write(what);
            })
    }
}

fn migrate(connection: &mut Connection, path: &Path) -> Result<(), OpenError> {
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
    for (applied, migration) in MIGRATIONS.iter().enumerate().skip(found) {
        let transaction = connection.transaction()?;
        transaction.execute_batch(migration)?;
        transaction.pragma_update(
            None,
            "user_version",
            i64::try_from(applied + 1).unwrap_or(i64::MAX),
        )?;
        transaction.commit()?;
    }
    Ok(())
}

// VACUUM INTO writes a consistent copy of a live database, but only into a missing or empty
// file. SQLite would create the file readable by all, so it gets the empty file with the
// database's mode. A copy from an earlier try at the same version is replaced.
fn back_up(connection: &Connection, path: &Path, version: usize) -> Result<(), OpenError> {
    let mut backup = path.as_os_str().to_owned();
    backup.push(format!(".v{version}.bak"));
    let failed = |err| OpenError::Backup { version, err };
    OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&backup)
        .map_err(|err| failed(Box::new(err)))?;
    connection
        .execute("VACUUM INTO ?1", [backup.to_string_lossy()])
        .map_err(|err| failed(Box::new(err)))?;
    Ok(())
}

// Discord IDs stay below 2^63, so they fit SQLite's signed integers.
fn sql_id(id: NonZeroU64) -> i64 {
    i64::try_from(id.get()).unwrap_or(i64::MAX)
}

fn discord_id(id: i64) -> Option<NonZeroU64> {
    NonZeroU64::new(u64::try_from(id).ok()?)
}

// A row whose UUID is not in the form that the store writes is left out.
fn player_uuid(text: String) -> Option<PlayerUuid> {
    PlayerUuid::parse(&text)
}

impl ToSql for PlayerUuid {
    fn to_sql(&self, assign: rusqlite::types::Assign) -> rusqlite::Result<()> {
        self.as_str().to_sql(assign)
    }
}

fn add_history(transaction: &rusqlite::Transaction<'_>, change: &Change) -> rusqlite::Result<()> {
    transaction.execute(
        "INSERT INTO history (at, member, setting, old, new) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            unix(change.at),
            sql_id(change.member),
            change.setting,
            change.old,
            change.new
        ],
    )?;
    Ok(())
}

fn unix(time: SystemTime) -> i64 {
    i64::try_from(bridge::unix(time)).unwrap_or(i64::MAX)
}

fn time(seconds: i64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(u64::try_from(seconds).unwrap_or_default())
}

pub enum StoreJob {
    Setting(Change),
    History(Change),
    Save(Part),
}

// SQLite blocks, so the writes leave the core's task, one at a time and in order. A write takes
// milliseconds, so a full queue means a stalled disk, and the core then waits instead of losing
// a write.
// Each failed write goes back to the core with its error, and so does the first write that works
// after one. The core's priority queue takes them, because one comes for each write at most.
pub fn spawn(
    store: Store,
    priority: mpsc::UnboundedSender<Event>,
) -> (mpsc::Sender<StoreJob>, JoinHandle<()>) {
    let (jobs, mut queue) = mpsc::channel(64);
    let worker = tokio::spawn(async move {
        let mut failing = false;
        while let Some(job) = queue.recv().await {
            let store = store.clone();
            let Ok(written) = tokio::task::spawn_blocking(move || match job {
                StoreJob::Setting(change) => store.change_setting(&change),
                StoreJob::History(change) => store.record_change(&change),
                StoreJob::Save(part) => store.save(&part, SystemTime::now()),
            })
            .await
            else {
                continue;
            };
            if written.is_err() || failing {
                failing = written.is_err();
                let _ = priority.send(Event::Written(written.map_err(|err| err.to_string())));
            }
        }
    });
    (jobs, worker)
}

#[cfg(test)]
mod database_tests;
#[cfg(test)]
mod link_tests;
#[cfg(test)]
mod player_tests;
#[cfg(test)]
mod tests;
