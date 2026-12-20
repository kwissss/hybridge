use std::num::NonZeroU64;

use super::{ReadError, Store, discord_id, sql_id};

impl Store {
    pub(super) fn bridge_server(&self) -> Result<Option<NonZeroU64>, ReadError> {
        let server = self.single(
            "the bridge's Discord server",
            "SELECT server FROM bridge_server",
            |row| row.get(0),
        )?;
        Ok(server.and_then(discord_id))
    }

    pub(super) fn save_bridge_server(&self, server: Option<NonZeroU64>) -> rusqlite::Result<()> {
        self.write("the bridge's Discord server", |transaction| {
            transaction.execute("DELETE FROM bridge_server", [])?;
            if let Some(server) = server {
                transaction.execute(
                    "INSERT INTO bridge_server (id, server) VALUES (1, ?1)",
                    [sql_id(server)],
                )?;
            }
            Ok(())
        })
    }
}
