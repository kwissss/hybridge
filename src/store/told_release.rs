use super::{ReadError, Store};

impl Store {
    pub(super) fn told_release(&self) -> Result<Option<String>, ReadError> {
        self.single(
            "the told release",
            "SELECT version FROM told_release",
            |row| row.get(0),
        )
    }

    pub(super) fn save_told_release(&self, version: Option<&str>) -> rusqlite::Result<()> {
        self.write("the told release", |transaction| {
            transaction.execute("DELETE FROM told_release", [])?;
            if let Some(version) = version {
                transaction.execute(
                    "INSERT INTO told_release (id, version) VALUES (1, ?1)",
                    [version],
                )?;
            }
            Ok(())
        })
    }
}
