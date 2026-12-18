use rusqlite::params;

use super::{Store, discord_id, sql_id, time, unix};
use crate::bridge::Ban;

impl Store {
    pub(super) fn bans(&self) -> Vec<Ban> {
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

    pub(super) fn save_bans(&self, bans: &[Ban]) {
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
}
