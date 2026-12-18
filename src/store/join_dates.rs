use rusqlite::params;

use super::{Store, time, unix};
use crate::bridge::JoinDate;

impl Store {
    pub(super) fn join_dates(&self) -> Vec<JoinDate> {
        self.rows(
            "the join dates",
            "SELECT uuid, joined, celebrated FROM join_dates ORDER BY rowid",
            [],
            |row| {
                Ok(Some(JoinDate {
                    uuid: row.get(0)?,
                    joined: time(row.get(1)?),
                    celebrated: row.get::<_, Option<i64>>(2)?.map(time),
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
