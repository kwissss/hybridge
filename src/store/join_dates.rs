use rusqlite::params;

use super::{ReadError, Store, player_uuid, time, unix};
use crate::bridge::JoinDate;

impl Store {
    pub(super) fn join_dates(&self) -> Result<Vec<JoinDate>, ReadError> {
        self.rows(
            "the join dates",
            "SELECT uuid, joined, celebrated FROM join_dates ORDER BY rowid",
            [],
            |row| {
                let joined = time(row.get(1)?);
                let celebrated = row.get::<_, Option<i64>>(2)?.map(time);
                Ok(player_uuid(row.get(0)?).map(|uuid| JoinDate {
                    uuid,
                    joined,
                    celebrated,
                }))
            },
        )
    }

    pub(super) fn save_join_dates(&self, dates: &[JoinDate]) -> rusqlite::Result<()> {
        self.write("the join dates", |transaction| {
            transaction.execute("DELETE FROM join_dates", [])?;
            let mut insert = transaction.prepare(
                "INSERT OR REPLACE INTO join_dates (uuid, joined, celebrated) \
                 VALUES (?1, ?2, ?3)",
            )?;
            for date in dates {
                insert.execute(params![
                    date.uuid,
                    unix(date.joined),
                    date.celebrated.map(unix)
                ])?;
            }
            Ok(())
        })
    }
}
