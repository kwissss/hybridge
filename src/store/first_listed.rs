use super::{ReadError, Store, player_uuid, time, unix};
use crate::bridge::{FirstListed, RowChanges};

impl Store {
    pub(super) fn first_listed(&self) -> Result<Vec<FirstListed>, ReadError> {
        self.rows(
            "the first listed times",
            "SELECT uuid, at FROM first_listed ORDER BY uuid",
            [],
            |row| {
                let at = time(row.get(1)?);
                Ok(player_uuid(row.get(0)?).map(|uuid| FirstListed { uuid, at }))
            },
        )
    }

    pub(super) fn save_first_listed(
        &self,
        changes: &RowChanges<FirstListed>,
    ) -> rusqlite::Result<()> {
        self.save_rows(
            "the first listed times",
            "first_listed",
            "INSERT INTO first_listed (uuid, at) VALUES (?1, ?2) \
             ON CONFLICT (uuid) DO UPDATE SET at = excluded.at",
            changes,
            |listed| (listed.uuid, unix(listed.at)),
        )
    }
}
