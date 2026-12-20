use super::{ReadError, Store};

impl Store {
    pub(super) fn been_in_guild(&self) -> Result<bool, ReadError> {
        let row = self.single(
            "whether the bridge account was in a guild",
            "SELECT 1 FROM been_in_guild",
            |_| Ok(()),
        )?;
        Ok(row.is_some())
    }

    pub(super) fn save_been_in_guild(&self, been: bool) -> rusqlite::Result<()> {
        self.write("whether the bridge account was in a guild", |transaction| {
            transaction.execute("DELETE FROM been_in_guild", [])?;
            if been {
                transaction.execute("INSERT INTO been_in_guild (id) VALUES (1)", [])?;
            }
            Ok(())
        })
    }
}
