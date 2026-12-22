use std::num::NonZeroU64;

use super::{ReadError, Store, discord_id, sql_id};

impl Store {
    pub(super) fn left_server(&self) -> Result<Option<NonZeroU64>, ReadError> {
        let server = self.single(
            "the Discord server that the bot left",
            "SELECT server FROM left_server",
            |row| row.get(0),
        )?;
        Ok(server.and_then(discord_id))
    }

    pub(super) fn save_left_server(&self, server: Option<NonZeroU64>) -> rusqlite::Result<()> {
        self.write("the Discord server that the bot left", |transaction| {
            transaction.execute("DELETE FROM left_server", [])?;
            if let Some(server) = server {
                transaction.execute(
                    "INSERT INTO left_server (id, server) VALUES (1, ?1)",
                    [sql_id(server)],
                )?;
            }
            Ok(())
        })
    }
}
