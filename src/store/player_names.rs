use rusqlite::params;

use super::{ReadError, Store, player_uuid, time, unix};
use crate::bridge::{PlayerName, PlayerNameChanges};

impl Store {
    pub(super) fn player_names(&self) -> Result<Vec<PlayerName>, ReadError> {
        self.rows(
            "the player names",
            "SELECT uuid, name, at FROM player_names ORDER BY at",
            [],
            |row| {
                let (name, at) = (row.get(1)?, time(row.get(2)?));
                Ok(player_uuid(row.get(0)?).map(|uuid| PlayerName { uuid, name, at }))
            },
        )
    }

    pub(super) fn save_player_names(&self, changes: &PlayerNameChanges) -> rusqlite::Result<()> {
        self.write("the player names", |transaction| {
            let mut upsert = transaction.prepare(
                "INSERT INTO player_names (uuid, name, at) VALUES (?1, ?2, ?3) \
                 ON CONFLICT (uuid) DO UPDATE SET name = excluded.name, at = excluded.at",
            )?;
            for answer in &changes.written {
                upsert.execute(params![answer.uuid, answer.name, unix(answer.at)])?;
            }
            let mut delete = transaction.prepare("DELETE FROM player_names WHERE uuid = ?1")?;
            for uuid in &changes.removed {
                delete.execute([uuid])?;
            }
            Ok(())
        })
    }
}
