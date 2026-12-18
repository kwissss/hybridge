use std::fs::OpenOptions;
use std::num::NonZeroU64;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OptionalExtension, params};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tracing::warn;

use crate::bridge::{
    self, Ban, Change, Departure, InactivityNotice, JoinDate, LimitUse, Link, MotdSchedule,
    PendingApproval, PlayerName, Refusal, Seen, WaitlistState,
};

mod approvals;
mod departures;
mod inactivity;
mod join_dates;
mod limits;
mod motd;
mod player_names;
mod waitlist;

pub const DATABASE: &str = "/config/hybridge.db";

// Each entry moves the schema one version up. An entry never changes after a release, and
// SQLite's user_version holds the number of entries applied.
const MIGRATIONS: &[&str] = &[
    "
    CREATE TABLE links (discord INTEGER PRIMARY KEY, minecraft TEXT NOT NULL);
    CREATE TABLE mutes (player TEXT PRIMARY KEY, until INTEGER NOT NULL);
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
",
    "
    CREATE TABLE link_notices (discord INTEGER PRIMARY KEY, minecraft TEXT NOT NULL);
    CREATE TABLE link_refusals (
        minecraft TEXT PRIMARY KEY COLLATE NOCASE,
        discord INTEGER NOT NULL,
        named TEXT
    );
",
    "
    CREATE TABLE last_seen (uuid TEXT PRIMARY KEY, name TEXT NOT NULL, at INTEGER NOT NULL);
",
    "
    CREATE TABLE bans (
        uuid TEXT PRIMARY KEY,
        player TEXT NOT NULL,
        reason TEXT NOT NULL,
        officer INTEGER NOT NULL,
        at INTEGER NOT NULL,
        until INTEGER
    );
",
    "
    CREATE TABLE waitlist (place INTEGER PRIMARY KEY, member INTEGER NOT NULL);
    CREATE TABLE sign_up (
        id INTEGER PRIMARY KEY CHECK (id = 1),
        channel INTEGER NOT NULL,
        message INTEGER NOT NULL
    );
    CREATE TABLE offers (
        member INTEGER PRIMARY KEY,
        player TEXT NOT NULL,
        uuid TEXT,
        until INTEGER NOT NULL,
        dm_channel INTEGER,
        dm_message INTEGER
    );
",
    "
    CREATE TABLE motd_schedule (
        id INTEGER PRIMARY KEY CHECK (id = 1),
        lines TEXT NOT NULL,
        start_at INTEGER NOT NULL,
        end_at INTEGER,
        officer INTEGER NOT NULL,
        previous TEXT
    );
",
    "
    CREATE TABLE inactivity (
        member INTEGER PRIMARY KEY,
        reason TEXT NOT NULL,
        until INTEGER NOT NULL
    );
",
    "
    CREATE TABLE limit_uses (officer INTEGER NOT NULL, action TEXT NOT NULL, at INTEGER NOT NULL);
",
    "
    CREATE TABLE join_dates (uuid TEXT PRIMARY KEY, joined INTEGER NOT NULL, celebrated INTEGER);
",
    "
    CREATE TABLE departures (
        uuid TEXT NOT NULL,
        name TEXT NOT NULL,
        at INTEGER NOT NULL,
        officer INTEGER,
        kicker TEXT,
        reason TEXT
    );
",
    "
    CREATE TABLE approvals (
        channel INTEGER NOT NULL,
        message INTEGER NOT NULL,
        officer INTEGER NOT NULL,
        command TEXT NOT NULL,
        player TEXT NOT NULL
    );
",
    "
    CREATE TABLE player_names (uuid TEXT PRIMARY KEY, name TEXT NOT NULL, at INTEGER NOT NULL);
",
    // The core gives the older rows their UUID at start, through the player directory.
    "
    ALTER TABLE links ADD COLUMN uuid TEXT;
    ALTER TABLE link_notices ADD COLUMN uuid TEXT;
",
];

#[derive(Debug)]
pub enum OpenError {
    Newer { found: usize, known: usize },
    Sqlite(rusqlite::Error),
    File(std::io::Error),
}

impl std::fmt::Display for OpenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OpenError::Newer { found, known } => write!(
                f,
                "{DATABASE} has schema version {found}, but this Hybridge knows only up to \
                 {known}. A newer Hybridge wrote it, so start that version again."
            ),
            OpenError::Sqlite(err) => write!(f, "cannot open {DATABASE}: {err}"),
            OpenError::File(err) => write!(f, "cannot create {DATABASE}: {err}"),
        }
    }
}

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
        migrate(&mut connection)?;
        Ok(Self {
            connection: Arc::new(Mutex::new(connection)),
        })
    }

    fn connection(&self) -> MutexGuard<'_, Connection> {
        self.connection
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub fn links(&self) -> Vec<Link> {
        self.rows(
            "links",
            "SELECT discord, uuid, minecraft FROM links ORDER BY rowid",
            [],
            |row| {
                let (uuid, minecraft) = (row.get(1)?, row.get(2)?);
                Ok(discord_id(row.get(0)?).map(|discord| Link {
                    discord,
                    uuid,
                    minecraft,
                }))
            },
        )
    }

    pub fn save_links(&self, links: &[Link]) {
        self.write("links", |transaction| {
            transaction.execute("DELETE FROM links", [])?;
            for link in links {
                transaction.execute(
                    "INSERT OR REPLACE INTO links (discord, uuid, minecraft) VALUES (?1, ?2, ?3)",
                    params![sql_id(link.discord), link.uuid, link.minecraft],
                )?;
            }
            Ok(())
        });
    }

    pub fn link_notices(&self) -> Vec<Link> {
        self.rows(
            "link notices",
            "SELECT discord, uuid, minecraft FROM link_notices ORDER BY rowid",
            [],
            |row| {
                let (uuid, minecraft) = (row.get(1)?, row.get(2)?);
                Ok(discord_id(row.get(0)?).map(|discord| Link {
                    discord,
                    uuid,
                    minecraft,
                }))
            },
        )
    }

    pub fn save_link_notices(&self, notices: &[Link]) {
        self.write("link notices", |transaction| {
            transaction.execute("DELETE FROM link_notices", [])?;
            for link in notices {
                transaction.execute(
                    "INSERT OR REPLACE INTO link_notices (discord, uuid, minecraft) VALUES (?1, ?2, ?3)",
                    params![sql_id(link.discord), link.uuid, link.minecraft],
                )?;
            }
            Ok(())
        });
    }

    pub fn link_refusals(&self) -> Vec<Refusal> {
        self.rows(
            "link refusals",
            "SELECT minecraft, discord, named FROM link_refusals ORDER BY rowid",
            [],
            |row| {
                let (player, named) = (row.get(0)?, row.get(2)?);
                Ok(discord_id(row.get(1)?).map(|member| Refusal {
                    player,
                    member,
                    named,
                }))
            },
        )
    }

    pub fn save_link_refusals(&self, refusals: &[Refusal]) {
        self.write("link refusals", |transaction| {
            transaction.execute("DELETE FROM link_refusals", [])?;
            for refusal in refusals {
                transaction.execute(
                    "INSERT OR REPLACE INTO link_refusals (minecraft, discord, named) \
                     VALUES (?1, ?2, ?3)",
                    params![refusal.player, sql_id(refusal.member), refusal.named],
                )?;
            }
            Ok(())
        });
    }

    pub fn bans(&self) -> Vec<Ban> {
        self.rows(
            "bans",
            "SELECT uuid, player, reason, officer, at, until FROM bans ORDER BY rowid",
            [],
            |row| {
                let (uuid, player, reason) = (row.get(0)?, row.get(1)?, row.get(2)?);
                let (at, until) = (time(row.get(4)?), row.get::<_, Option<i64>>(5)?.map(time));
                Ok(discord_id(row.get(3)?).map(|officer| Ban {
                    uuid,
                    player,
                    reason,
                    officer,
                    at,
                    until,
                }))
            },
        )
    }

    pub fn save_bans(&self, bans: &[Ban]) {
        self.write("bans", |transaction| {
            transaction.execute("DELETE FROM bans", [])?;
            for ban in bans {
                transaction.execute(
                    "INSERT OR REPLACE INTO bans (uuid, player, reason, officer, at, until) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![
                        ban.uuid,
                        ban.player,
                        ban.reason,
                        sql_id(ban.officer),
                        unix(ban.at),
                        ban.until.map(unix)
                    ],
                )?;
            }
            Ok(())
        });
    }

    // The core has no clock of its own, so the store keeps each mute's end as Unix time and
    // the core gets the time left.
    pub fn mutes(&self, now: SystemTime) -> Vec<(String, Duration)> {
        let now = unix(now);
        self.rows(
            "mutes",
            "SELECT player, until FROM mutes WHERE until > ?1",
            [now],
            |row| {
                let until: i64 = row.get(1)?;
                Ok(Some((
                    row.get(0)?,
                    Duration::from_secs(until.saturating_sub(now).unsigned_abs()),
                )))
            },
        )
    }

    pub fn save_mutes(&self, mutes: &[(String, Duration)], now: SystemTime) {
        let now = unix(now);
        self.write("mutes", |transaction| {
            transaction.execute("DELETE FROM mutes", [])?;
            for (player, left) in mutes {
                let left = i64::try_from(left.as_secs()).unwrap_or(i64::MAX);
                transaction.execute(
                    "INSERT OR REPLACE INTO mutes (player, until) VALUES (?1, ?2)",
                    params![player, now.saturating_add(left)],
                )?;
            }
            Ok(())
        });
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
        self.write("the Microsoft token", |transaction| {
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
        self.write("the Microsoft token", |transaction| {
            transaction.execute(
                "UPDATE microsoft_token SET token = ?2 WHERE id = 1 AND token = ?1",
                [old, new],
            )?;
            Ok(())
        });
    }

    pub fn clear_microsoft_token(&self) {
        self.write("the Microsoft token", |transaction| {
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
    pub fn change_setting(&self, change: &Change) {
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
        });
    }

    pub fn history(&self, limit: usize) -> Vec<Change> {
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

    pub fn last_seen(&self) -> Vec<Seen> {
        self.rows(
            "the last seen times",
            "SELECT uuid, name, at FROM last_seen ORDER BY rowid",
            [],
            |row| {
                Ok(Some(Seen {
                    uuid: row.get(0)?,
                    name: row.get(1)?,
                    at: time(row.get(2)?),
                }))
            },
        )
    }

    pub fn save_seen(&self, seen: &Seen) {
        self.write("a last seen time", |transaction| {
            transaction.execute(
                "INSERT OR REPLACE INTO last_seen (uuid, name, at) VALUES (?1, ?2, ?3)",
                params![seen.uuid, seen.name, unix(seen.at)],
            )?;
            Ok(())
        });
    }

    pub fn forget_seen(&self, uuid: &str) {
        self.write("a last seen time", |transaction| {
            transaction.execute("DELETE FROM last_seen WHERE uuid = ?1", [uuid])?;
            Ok(())
        });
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
        what: &str,
        change: impl FnOnce(&rusqlite::Transaction<'_>) -> rusqlite::Result<()>,
    ) {
        let mut connection = self.connection();
        let written = connection.transaction().and_then(|transaction| {
            change(&transaction)?;
            transaction.commit()
        });
        if let Err(err) = written {
            warn!(error = %err, what, "cannot write to the database");
        }
    }
}

fn migrate(connection: &mut Connection) -> Result<(), OpenError> {
    let found: usize = connection
        .query_row("PRAGMA user_version", [], |row| row.get::<_, i64>(0))
        .map(|version| usize::try_from(version).unwrap_or(usize::MAX))?;
    if found > MIGRATIONS.len() {
        return Err(OpenError::Newer {
            found,
            known: MIGRATIONS.len(),
        });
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

// Discord IDs stay below 2^63, so they fit SQLite's signed integers.
fn sql_id(id: NonZeroU64) -> i64 {
    i64::try_from(id.get()).unwrap_or(i64::MAX)
}

fn discord_id(id: i64) -> Option<NonZeroU64> {
    NonZeroU64::new(u64::try_from(id).ok()?)
}

fn unix(time: SystemTime) -> i64 {
    i64::try_from(bridge::unix(time)).unwrap_or(i64::MAX)
}

fn time(seconds: i64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(u64::try_from(seconds).unwrap_or_default())
}

pub enum StoreJob {
    Links(Vec<Link>),
    LinkNotices(Vec<Link>),
    LinkRefusals(Vec<Refusal>),
    Mutes(Vec<(String, Duration)>),
    Setting(Change),
    Seen(Seen),
    JoinDate(JoinDate),
    PlayerName(PlayerName),
    Departure(Departure),
    ForgetSeen(String),
    Bans(Vec<Ban>),
    LimitUses(Vec<LimitUse>),
    PendingApprovals(Vec<PendingApproval>),
    Waitlist(WaitlistState),
    MotdSchedule(Option<MotdSchedule>),
    InactivityNotices(Vec<InactivityNotice>),
}

// SQLite blocks, so the writes leave the core's task, one at a time and in order.
pub fn spawn(store: Store) -> (mpsc::UnboundedSender<StoreJob>, JoinHandle<()>) {
    let (jobs, mut queue) = mpsc::unbounded_channel();
    let worker = tokio::spawn(async move {
        while let Some(job) = queue.recv().await {
            let store = store.clone();
            let _ = tokio::task::spawn_blocking(move || match job {
                StoreJob::Links(links) => store.save_links(&links),
                StoreJob::LinkNotices(notices) => store.save_link_notices(&notices),
                StoreJob::LinkRefusals(refusals) => store.save_link_refusals(&refusals),
                StoreJob::Mutes(mutes) => store.save_mutes(&mutes, SystemTime::now()),
                StoreJob::Setting(change) => store.change_setting(&change),
                StoreJob::Seen(seen) => store.save_seen(&seen),
                StoreJob::ForgetSeen(uuid) => store.forget_seen(&uuid),
                StoreJob::JoinDate(date) => store.save_join_date(&date),
                StoreJob::PlayerName(name) => store.save_player_name(&name),
                StoreJob::Departure(departure) => store.save_departure(&departure),
                StoreJob::Bans(bans) => store.save_bans(&bans),
                StoreJob::LimitUses(uses) => store.save_limit_uses(&uses),
                StoreJob::PendingApprovals(pending) => store.save_pending_approvals(&pending),
                StoreJob::Waitlist(waitlist) => store.save_waitlist(&waitlist, SystemTime::now()),
                StoreJob::MotdSchedule(schedule) => store.save_motd_schedule(schedule.as_ref()),
                StoreJob::InactivityNotices(notices) => store.save_inactivity_notices(&notices),
            })
            .await;
        }
    });
    (jobs, worker)
}

#[cfg(test)]
mod tests;
