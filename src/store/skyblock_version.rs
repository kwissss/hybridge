use super::{ReadError, Store};

impl Store {
    pub(super) fn skyblock_version(&self) -> Result<Option<String>, ReadError> {
        self.single(
            "the SkyBlock version",
            "SELECT version FROM skyblock_version",
            |row| row.get(0),
        )
    }

    pub(super) fn save_skyblock_version(&self, version: Option<&str>) -> rusqlite::Result<()> {
        self.write("the SkyBlock version", |transaction| {
            transaction.execute("DELETE FROM skyblock_version", [])?;
            if let Some(version) = version {
                transaction.execute(
                    "INSERT INTO skyblock_version (id, version) VALUES (1, ?1)",
                    [version],
                )?;
            }
            Ok(())
        })
    }
}
