use std::time::SystemTime;

use super::{ReadError, Store, time, unix};
use crate::bridge::ExperienceDay;

impl Store {
    // Hypixel's days are dates such as 2026-12-21, so they compare as text.
    pub(super) fn save_guild_experience(
        &self,
        days: &[ExperienceDay],
        now: SystemTime,
    ) -> rusqlite::Result<()> {
        self.write("the guild experience", |transaction| {
            let mut upsert = transaction.prepare(
                "INSERT INTO guild_experience (uuid, day, experience) VALUES (?1, ?2, ?3) \
                 ON CONFLICT (uuid, day) DO UPDATE SET experience = excluded.experience",
            )?;
            for row in days {
                let experience = i64::try_from(row.experience).unwrap_or(i64::MAX);
                upsert.execute((row.uuid, row.day.as_str(), experience))?;
            }
            Ok(())
        })?;
        self.write("the guild experience", |transaction| {
            transaction.execute(
                "DELETE FROM guild_experience WHERE day < date(?1, 'unixepoch', '-365 days')",
                [unix(now)],
            )?;
            Ok(())
        })
    }

    pub(super) fn last_guild_data_read(&self) -> Result<Option<SystemTime>, ReadError> {
        let at = self.single(
            "the last guild data read",
            "SELECT at FROM guild_data_read",
            |row| row.get(0),
        )?;
        Ok(at.map(time))
    }

    pub(super) fn save_last_guild_data_read(&self, at: Option<SystemTime>) -> rusqlite::Result<()> {
        self.write("the last guild data read", |transaction| {
            transaction.execute("DELETE FROM guild_data_read", [])?;
            if let Some(at) = at {
                transaction.execute(
                    "INSERT INTO guild_data_read (id, at) VALUES (1, ?1)",
                    [unix(at)],
                )?;
            }
            Ok(())
        })
    }
}
