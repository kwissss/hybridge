use std::time::{Duration, UNIX_EPOCH};

use rusqlite::params;

use super::{Store, discord_id, sql_id, unix};
use crate::bridge::{DailyLimit, LimitUse};

impl Store {
    pub fn limit_uses(&self) -> Vec<LimitUse> {
        self.rows(
            "limit uses",
            "SELECT officer, action, at FROM limit_uses ORDER BY rowid",
            [],
            |row| {
                let action: String = row.get(1)?;
                let at = UNIX_EPOCH
                    + Duration::from_secs(u64::try_from(row.get::<_, i64>(2)?).unwrap_or(0));
                Ok(discord_id(row.get(0)?)
                    .zip(DailyLimit::from_name(&action))
                    .map(|(officer, limit)| LimitUse { officer, limit, at }))
            },
        )
    }

    pub fn save_limit_uses(&self, uses: &[LimitUse]) {
        self.write("limit uses", |transaction| {
            transaction.execute("DELETE FROM limit_uses", [])?;
            for used in uses {
                transaction.execute(
                    "INSERT INTO limit_uses (officer, action, at) VALUES (?1, ?2, ?3)",
                    params![sql_id(used.officer), used.limit.name(), unix(used.at)],
                )?;
            }
            Ok(())
        });
    }
}
