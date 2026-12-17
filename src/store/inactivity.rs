use std::time::{Duration, UNIX_EPOCH};

use rusqlite::params;

use super::{Store, discord_id, sql_id, unix};
use crate::bridge::InactivityNotice;

impl Store {
    pub fn inactivity_notices(&self) -> Vec<InactivityNotice> {
        self.rows(
            "inactivity notices",
            "SELECT member, reason, until FROM inactivity ORDER BY until",
            [],
            |row| {
                let until = u64::try_from(row.get::<_, i64>(2)?).unwrap_or_default();
                let reason = row.get(1)?;
                Ok(discord_id(row.get(0)?).map(|member| InactivityNotice {
                    member,
                    reason,
                    until: UNIX_EPOCH + Duration::from_secs(until),
                }))
            },
        )
    }

    pub fn save_inactivity_notices(&self, notices: &[InactivityNotice]) {
        self.write("inactivity notices", |transaction| {
            transaction.execute("DELETE FROM inactivity", [])?;
            for notice in notices {
                transaction.execute(
                    "INSERT OR REPLACE INTO inactivity (member, reason, until) VALUES (?1, ?2, ?3)",
                    params![sql_id(notice.member), notice.reason, unix(notice.until)],
                )?;
            }
            Ok(())
        });
    }
}
