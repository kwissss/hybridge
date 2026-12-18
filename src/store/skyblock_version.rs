use rusqlite::OptionalExtension;
use tracing::warn;

use super::Store;

impl Store {
    pub(super) fn skyblock_version(&self) -> Option<String> {
        self.connection()
            .query_row("SELECT version FROM skyblock_version", [], |row| row.get(0))
            .optional()
            .inspect_err(|err| warn!(error = %err, "cannot read the SkyBlock version"))
            .ok()
            .flatten()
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
