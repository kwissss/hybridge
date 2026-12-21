use rusqlite::params;

use super::{ReadError, Store, time, unix};
use crate::bridge::Downtime;

impl Store {
    pub(super) fn downtimes(&self) -> Result<Vec<Downtime>, ReadError> {
        self.rows(
            "the downtimes",
            "SELECT since, until, clean_stop FROM downtimes ORDER BY since",
            [],
            |row| {
                Ok(Some(Downtime {
                    since: time(row.get(0)?),
                    until: row.get::<_, Option<i64>>(1)?.map(time),
                    clean_stop: row.get(2)?,
                }))
            },
        )
    }

    pub(super) fn save_downtimes(&self, downtimes: &[Downtime]) -> rusqlite::Result<()> {
        self.write("the downtimes", |transaction| {
            transaction.execute("DELETE FROM downtimes", [])?;
            let mut insert = transaction.prepare(
                "INSERT OR REPLACE INTO downtimes (since, until, clean_stop) VALUES (?1, ?2, ?3)",
            )?;
            for downtime in downtimes {
                insert.execute(params![
                    unix(downtime.since),
                    downtime.until.map(unix),
                    downtime.clean_stop
                ])?;
            }
            Ok(())
        })
    }
}
