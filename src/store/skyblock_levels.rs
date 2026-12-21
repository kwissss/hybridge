use rusqlite::params;

use super::{ReadError, Store, player_uuid, time, unix};
use crate::bridge::{LevelChanges, SkyBlockLevel};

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

    pub(super) fn save_skyblock_levels(&self, changes: &LevelChanges) -> rusqlite::Result<()> {
        self.write("the SkyBlock levels", |transaction| {
            let mut upsert = transaction.prepare(
                "INSERT INTO skyblock_levels (uuid, level, at) VALUES (?1, ?2, ?3) \
                 ON CONFLICT (uuid) DO UPDATE SET level = excluded.level, at = excluded.at",
            )?;
            for row in &changes.written {
                let level = i64::try_from(row.level).unwrap_or(i64::MAX);
                upsert.execute(params![row.uuid, level, unix(row.at)])?;
            }
            let mut delete = transaction.prepare("DELETE FROM skyblock_levels WHERE uuid = ?1")?;
            for uuid in &changes.removed {
                delete.execute([uuid])?;
            }
            Ok(())
        })
    }
}
