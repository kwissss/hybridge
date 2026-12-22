use super::{ReadError, Store};

impl Store {
    pub(super) fn announced_version(&self) -> Result<Option<String>, ReadError> {
        self.single(
            "the announced version",
            "SELECT version FROM announced_version",
            |row| row.get(0),
        )
    }

    pub(super) fn save_announced_version(&self, version: Option<&str>) -> rusqlite::Result<()> {
        self.write("the announced version", |transaction| {
            transaction.execute("DELETE FROM announced_version", [])?;
            if let Some(version) = version {
                transaction.execute(
                    "INSERT INTO announced_version (id, version) VALUES (1, ?1)",
                    [version],
                )?;
            }
            Ok(())
        })
    }
}
