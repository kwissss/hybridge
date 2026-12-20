use rusqlite::params;

use super::{ReadError, Store, discord_id, player_uuid, sql_id, time, unix};
use crate::bridge::Ban;

impl Store {
    pub(super) fn bans(&self) -> Result<Vec<Ban>, ReadError> {
        self.rows(
            "bans",
            "SELECT uuid, reason, officer, at, until FROM bans ORDER BY place",
            [],
            |row| {
                let (uuid, reason) = (player_uuid(row.get(0)?), row.get(1)?);
                let (at, until) = (time(row.get(3)?), row.get::<_, Option<i64>>(4)?.map(time));
                Ok(uuid
                    .zip(discord_id(row.get(2)?))
                    .map(|(uuid, officer)| Ban {
                        uuid,
                        reason,
                        officer,
                        at,
                        until,
                    }))
            },
        )
    }

    pub(super) fn save_bans(&self, bans: &[Ban]) -> rusqlite::Result<()> {
        self.write("bans", |transaction| {
            transaction.execute("DELETE FROM bans", [])?;
            let mut insert = transaction.prepare(
                "INSERT OR REPLACE INTO bans (uuid, reason, officer, at, until, place) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )?;
            for (place, ban) in (0_i64..).zip(bans) {
                insert.execute(params![
                    ban.uuid,
                    ban.reason,
                    sql_id(ban.officer),
                    unix(ban.at),
                    ban.until.map(unix),
                    place
                ])?;
            }
            Ok(())
        })
    }
}
