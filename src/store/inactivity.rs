use rusqlite::params;

use super::{ReadError, Store, discord_id, sql_id, time, unix};
use crate::bridge::InactivityNotice;

impl Store {
    pub(super) fn inactivity_notices(&self) -> Result<Vec<InactivityNotice>, ReadError> {
        self.rows(
            "inactivity notices",
            "SELECT member, reason, until FROM inactivity ORDER BY until",
            [],
            |row| {
                let (reason, until) = (row.get(1)?, time(row.get(2)?));
                Ok(discord_id(row.get(0)?).map(|member| InactivityNotice {
                    member,
                    reason,
                    until,
                }))
            },
        )
    }

    pub(super) fn save_inactivity_notices(
        &self,
        notices: &[InactivityNotice],
    ) -> rusqlite::Result<()> {
        self.write("inactivity notices", |transaction| {
            transaction.execute("DELETE FROM inactivity", [])?;
            let mut insert = transaction.prepare(
                "INSERT OR REPLACE INTO inactivity (member, reason, until) VALUES (?1, ?2, ?3)",
            )?;
            for notice in notices {
                insert.execute(params![
                    sql_id(notice.member),
                    notice.reason,
                    unix(notice.until)
                ])?;
            }
            Ok(())
        })
    }
}
