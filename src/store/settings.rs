use rusqlite::params;

use super::{ReadError, Store, discord_id, sql_id, time, unix};
use crate::bridge::Change;

impl Store {
    pub fn settings(&self) -> Result<Vec<(String, String)>, ReadError> {
        self.rows(
            "the settings",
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

    pub fn forget_settings(&self, keys: &[&str]) -> rusqlite::Result<()> {
        self.write("settings", |transaction| {
            for key in keys {
                transaction.execute("DELETE FROM settings WHERE key = ?1", [key])?;
            }
            Ok(())
        })
    }

    // A change of kept state, whose part saves on its own.
    pub fn record_change(&self, change: &Change) -> rusqlite::Result<()> {
        self.write("the change history", |transaction| {
            add_history(transaction, change)
        })
    }

    pub(super) fn history(&self, limit: usize) -> Result<Vec<Change>, ReadError> {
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
