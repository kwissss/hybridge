use rusqlite::params;

use super::{ReadError, Store, sql_id, waitlist::message};
use crate::bridge::MessageRef;

impl Store {
    pub(super) fn link_message(&self) -> Result<Option<MessageRef>, ReadError> {
        let posted = self.single(
            "the link message",
            "SELECT channel, message FROM link_message",
            |row| Ok(message(row.get(0)?, row.get(1)?)),
        )?;
        Ok(posted.flatten())
    }

    pub(super) fn save_link_message(&self, posted: Option<MessageRef>) -> rusqlite::Result<()> {
        self.write("the link message", |transaction| {
            transaction.execute("DELETE FROM link_message", [])?;
            if let Some(posted) = posted {
                transaction.execute(
                    "INSERT INTO link_message (id, channel, message) VALUES (1, ?1, ?2)",
                    params![sql_id(posted.channel), sql_id(posted.message)],
                )?;
            }
            Ok(())
        })
    }
}
