use std::time::SystemTime;

use rusqlite::{OptionalExtension, params};
use tracing::warn;

use super::{Store, time, unix};
use crate::bridge::{Rank, RankRule};

impl Store {
    pub(super) fn rank_rules(&self) -> Vec<RankRule> {
        self.rows(
            "the rank rules",
            "SELECT rank, experience, days, level FROM rank_rules ORDER BY rowid",
            [],
            |row| {
                Ok(Some(RankRule {
                    rank: Rank::from(row.get::<_, String>(0)?),
                    experience: row.get(1)?,
                    days: row.get(2)?,
                    level: row.get(3)?,
                }))
            },
        )
    }

    pub(super) fn save_rank_rules(&self, rules: &[RankRule]) -> rusqlite::Result<()> {
        self.write("the rank rules", |transaction| {
            transaction.execute("DELETE FROM rank_rules", [])?;
            let mut insert = transaction.prepare(
                "INSERT OR REPLACE INTO rank_rules (rank, experience, days, level) \
                 VALUES (?1, ?2, ?3, ?4)",
            )?;
            for rule in rules {
                insert.execute(params![
                    rule.rank.as_str(),
                    rule.experience,
                    rule.days,
                    rule.level
                ])?;
            }
            Ok(())
        })
    }

    pub(super) fn last_rank_run(&self) -> Option<SystemTime> {
        self.connection()
            .query_row("SELECT at FROM rank_run", [], |row| row.get(0))
            .optional()
            .inspect_err(|err| warn!(error = %err, "cannot read the last rank run"))
            .ok()
            .flatten()
            .map(time)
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
