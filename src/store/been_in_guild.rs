use rusqlite::OptionalExtension;
use tracing::warn;

use super::Store;

impl Store {
    pub(super) fn been_in_guild(&self) -> bool {
        self.connection()
            .query_row("SELECT 1 FROM been_in_guild", [], |_| Ok(()))
            .optional()
            .inspect_err(
                |err| warn!(error = %err, "cannot read whether the bridge account was in a guild"),
            )
            .ok()
            .flatten()
            .is_some()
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
