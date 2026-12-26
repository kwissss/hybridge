use std::time::SystemTime;

use rusqlite::params;

use super::{ReadError, Store, time, unix};
use crate::bridge::{Rank, RankRule};

impl Store {
    pub(super) fn rank_rules(&self) -> Result<Vec<RankRule>, ReadError> {
        self.rows(
            "the rank rules",
            "SELECT rank, experience, days, level, global_place FROM rank_rules \
             ORDER BY place",
            [],
            |row| {
                Ok(Some(RankRule {
                    rank: Rank::from(row.get::<_, String>(0)?),
                    experience: row.get(1)?,
                    days: row.get(2)?,
                    level: row.get(3)?,
                    global_place: row.get(4)?,
                }))
            },
        )
    }

    pub(super) fn save_rank_rules(&self, rules: &[RankRule]) -> rusqlite::Result<()> {
        self.write("the rank rules", |transaction| {
            transaction.execute("DELETE FROM rank_rules", [])?;
            let mut insert = transaction.prepare(
                "INSERT OR REPLACE INTO rank_rules \
                 (rank, experience, days, level, global_place, place) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )?;
            for (place, rule) in (0_i64..).zip(rules) {
                insert.execute(params![
                    rule.rank.as_str(),
                    rule.experience,
                    rule.days,
                    rule.level,
                    rule.global_place,
                    place
                ])?;
            }
            Ok(())
        })
    }

    pub(super) fn last_rank_run(&self) -> Result<Option<SystemTime>, ReadError> {
        let at = self.single("the last rank run", "SELECT at FROM rank_run", |row| {
            row.get(0)
        })?;
        Ok(at.map(time))
    }

    pub(super) fn save_last_rank_run(&self, at: Option<SystemTime>) -> rusqlite::Result<()> {
        self.write("the last rank run", |transaction| {
            transaction.execute("DELETE FROM rank_run", [])?;
            if let Some(at) = at {
                transaction.execute("INSERT INTO rank_run (id, at) VALUES (1, ?1)", [unix(at)])?;
            }
            Ok(())
        })
    }
}
