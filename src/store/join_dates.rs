use std::time::{Duration, UNIX_EPOCH};

use rusqlite::params;

use super::{Store, unix};
use crate::bridge::JoinDate;

impl Store {
    pub fn join_dates(&self) -> Vec<JoinDate> {
        let time =
            |seconds: i64| UNIX_EPOCH + Duration::from_secs(u64::try_from(seconds).unwrap_or(0));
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

    pub fn save_join_date(&self, date: &JoinDate) {
        self.write("a join date", |transaction| {
            transaction.execute(
                "INSERT INTO join_dates (uuid, joined, celebrated) VALUES (?1, ?2, ?3) \
                 ON CONFLICT (uuid) DO UPDATE SET joined = ?2, celebrated = ?3",
                params![date.uuid, unix(date.joined), date.celebrated.map(unix)],
            )?;
            Ok(())
        });
    }
}
