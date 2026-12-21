use super::{ReadError, Store, player_uuid, time, unix};
use crate::bridge::{PlayerName, RowChanges};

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

    pub(super) fn save_player_names(
        &self,
        changes: &RowChanges<PlayerName>,
    ) -> rusqlite::Result<()> {
        self.save_rows(
            "the player names",
            "player_names",
            "INSERT INTO player_names (uuid, name, at) VALUES (?1, ?2, ?3) \
             ON CONFLICT (uuid) DO UPDATE SET name = excluded.name, at = excluded.at",
            changes,
            |answer| (answer.uuid, answer.name.as_str(), unix(answer.at)),
        )
    }
}
