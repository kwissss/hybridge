use rusqlite::{OptionalExtension, params};
use tracing::warn;

use super::{Store, discord_id, sql_id};
use crate::bridge::{MessageRef, WaitlistState};

impl Store {
    pub fn waitlist(&self) -> WaitlistState {
        let queue = self.rows(
            "the waitlist",
            "SELECT member FROM waitlist ORDER BY place",
            [],
            |row| Ok(discord_id(row.get(0)?)),
        );
        let sign_up = self
            .connection()
            .query_row("SELECT channel, message FROM sign_up", [], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .optional()
            .inspect_err(|err| warn!(error = %err, "cannot read the sign-up message"))
            .ok()
            .flatten()
            .and_then(|(channel, message)| {
                Some(MessageRef {
                    channel: discord_id(channel)?,
                    message: discord_id(message)?,
                })
            });
        WaitlistState { queue, sign_up }
    }

    pub fn save_waitlist(&self, waitlist: &WaitlistState) {
        self.write("the waitlist", |transaction| {
            transaction.execute("DELETE FROM waitlist", [])?;
            for (place, member) in (0_i64..).zip(&waitlist.queue) {
                transaction.execute(
                    "INSERT INTO waitlist (place, member) VALUES (?1, ?2)",
                    params![place, sql_id(*member)],
                )?;
            }
            transaction.execute("DELETE FROM sign_up", [])?;
            if let Some(sign_up) = waitlist.sign_up {
                transaction.execute(
                    "INSERT INTO sign_up (id, channel, message) VALUES (1, ?1, ?2)",
                    params![sql_id(sign_up.channel), sql_id(sign_up.message)],
                )?;
            }
            Ok(())
        });
    }
}
