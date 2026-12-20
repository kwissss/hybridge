use rusqlite::params;

use super::{ReadError, Store, discord_id, sql_id, time, unix};
use crate::bridge::{DailyLimit, LimitUse};

impl Store {
    pub(super) fn limit_uses(&self) -> Result<Vec<LimitUse>, ReadError> {
        self.rows(
            "limit uses",
            "SELECT officer, action, at FROM limit_uses ORDER BY place",
            [],
            |row| {
                let action: String = row.get(1)?;
                let at = time(row.get(2)?);
                Ok(discord_id(row.get(0)?)
                    .zip(DailyLimit::from_name(&action))
                    .map(|(officer, limit)| LimitUse { officer, limit, at }))
            },
        )
    }

    pub(super) fn save_limit_uses(&self, uses: &[LimitUse]) -> rusqlite::Result<()> {
        self.write("limit uses", |transaction| {
            transaction.execute("DELETE FROM limit_uses", [])?;
            let mut insert = transaction.prepare(
                "INSERT INTO limit_uses (officer, action, at, place) VALUES (?1, ?2, ?3, ?4)",
            )?;
            for (place, used) in (0_i64..).zip(uses) {
                insert.execute(params![
                    sql_id(used.officer),
                    used.limit.name(),
                    unix(used.at),
                    place
                ])?;
            }
            Ok(())
        })
    }
}
