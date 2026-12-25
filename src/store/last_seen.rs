use super::{ReadError, Store, player_uuid, time, unix};
use crate::bridge::{RowChanges, Seen};

impl Store {
    pub(super) fn last_seen(&self) -> Result<Vec<Seen>, ReadError> {
        self.rows(
            "the last seen times",
            "SELECT uuid, at FROM last_seen ORDER BY uuid",
            [],
            |row| {
                let at = time(row.get(1)?);
                Ok(player_uuid(row.get(0)?).map(|uuid| Seen { uuid, at }))
            },
        )
    }

    pub(super) fn save_last_seen(&self, changes: &RowChanges<Seen>) -> rusqlite::Result<()> {
        self.save_rows(
            "the last seen times",
            "last_seen",
            "INSERT INTO last_seen (uuid, at) VALUES (?1, ?2) \
             ON CONFLICT (uuid) DO UPDATE SET at = excluded.at",
            changes,
            |seen| (seen.uuid, unix(seen.at)),
        )
    }
}
