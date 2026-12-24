use super::{ReadError, Store, player_uuid};
use crate::bridge::{PlayerUuid, RowChanges};

impl Store {
    pub(super) fn rank_holds(&self) -> Result<Vec<PlayerUuid>, ReadError> {
        self.rows(
            "the rank holds",
            "SELECT uuid FROM rank_holds ORDER BY uuid",
            [],
            |row| Ok(player_uuid(row.get(0)?)),
        )
    }

    pub(super) fn save_rank_holds(&self, changes: &RowChanges<PlayerUuid>) -> rusqlite::Result<()> {
        self.save_rows(
            "the rank holds",
            "rank_holds",
            "INSERT INTO rank_holds (uuid) VALUES (?1) ON CONFLICT (uuid) DO NOTHING",
            changes,
            |uuid| [uuid],
        )
    }
}
