use super::{ReadError, Store, player_uuid, time, unix};
use crate::bridge::{RowChanges, SkyBlockLevel};

impl Store {
    pub(super) fn skyblock_levels(&self) -> Result<Vec<SkyBlockLevel>, ReadError> {
        self.rows(
            "the SkyBlock levels",
            "SELECT uuid, level, at FROM skyblock_levels ORDER BY uuid",
            [],
            |row| {
                let level = u64::try_from(row.get::<_, i64>(1)?).unwrap_or_default();
                let at = time(row.get(2)?);
                Ok(player_uuid(row.get(0)?).map(|uuid| SkyBlockLevel { uuid, level, at }))
            },
        )
    }

    pub(super) fn save_skyblock_levels(
        &self,
        changes: &RowChanges<SkyBlockLevel>,
    ) -> rusqlite::Result<()> {
        self.save_rows(
            "the SkyBlock levels",
            "skyblock_levels",
            "INSERT INTO skyblock_levels (uuid, level, at) VALUES (?1, ?2, ?3) \
             ON CONFLICT (uuid) DO UPDATE SET level = excluded.level, at = excluded.at",
            changes,
            |row| {
                let level = i64::try_from(row.level).unwrap_or(i64::MAX);
                (row.uuid, level, unix(row.at))
            },
        )
    }
}
