use std::time::SystemTime;

use super::{ReadError, Store, player_uuid, time, unix};
use crate::bridge::{ExperienceDay, RowChanges};

impl Store {
    pub(super) fn guild_experience(&self) -> Result<Vec<ExperienceDay>, ReadError> {
        self.rows(
            "the guild experience",
            "SELECT uuid, day, experience FROM guild_experience ORDER BY uuid, day",
            [],
            |row| {
                let experience = u64::try_from(row.get::<_, i64>(2)?).unwrap_or_default();
                let day = row.get(1)?;
                Ok(player_uuid(row.get(0)?).map(|uuid| ExperienceDay {
                    uuid,
                    day,
                    experience,
                }))
            },
        )
    }

    // Hypixel's days are dates such as 2026-12-21, so they compare as text.
    pub(super) fn save_guild_experience(
        &self,
        changes: &RowChanges<ExperienceDay>,
        now: SystemTime,
    ) -> rusqlite::Result<()> {
        self.save_rows(
            "the guild experience",
            "guild_experience",
            "INSERT INTO guild_experience (uuid, day, experience) VALUES (?1, ?2, ?3) \
             ON CONFLICT (uuid, day) DO UPDATE SET experience = excluded.experience",
            changes,
            |row| {
                let experience = i64::try_from(row.experience).unwrap_or(i64::MAX);
                (row.uuid, row.day.as_str(), experience)
            },
        )?;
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
