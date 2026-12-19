use std::time::{Duration, SystemTime};

use rusqlite::{OptionalExtension, params};
use tracing::warn;

use super::{Store, discord_id, player_uuid, sql_id, unix};
use crate::bridge::{MessageRef, Offer, WaitlistState};

fn message(channel: Option<i64>, message: Option<i64>) -> Option<MessageRef> {
    Some(MessageRef {
        channel: discord_id(channel?)?,
        message: discord_id(message?)?,
    })
}

impl Store {
    // The core has no clock of its own, so the store keeps each offer's end as Unix time and
    // the core gets the time left. An offer that ended while the bridge was off ends at start.
    pub(super) fn waitlist(&self, now: SystemTime) -> WaitlistState {
        let now = unix(now);
        let queue = self.rows(
            "the waitlist",
            "SELECT member FROM waitlist ORDER BY place",
            [],
            |row| Ok(discord_id(row.get(0)?)),
        );
        let sign_up = self
            .connection()
            .query_row("SELECT channel, message FROM sign_up", [], |row| {
                Ok(message(row.get(0)?, row.get(1)?))
            })
            .optional()
            .inspect_err(|err| warn!(error = %err, "cannot read the sign-up message"))
            .ok()
            .flatten()
            .flatten();
        let offers = self.rows(
            "the waitlist offers",
            "SELECT member, uuid, until, dm_channel, dm_message FROM offers ORDER BY rowid",
            [],
            |row| {
                let until: i64 = row.get(2)?;
                let left = Duration::from_secs(u64::try_from(until - now).unwrap_or_default());
                let uuid = player_uuid(row.get(1)?);
                let dm = message(row.get(3)?, row.get(4)?);
                Ok(discord_id(row.get(0)?)
                    .zip(uuid)
                    .map(|(member, uuid)| Offer {
                        member,
                        uuid,
                        left,
                        dm,
                    }))
            },
        );
        WaitlistState {
            queue,
            sign_up,
            offers,
        }
    }

    pub(super) fn save_waitlist(
        &self,
        waitlist: &WaitlistState,
        now: SystemTime,
    ) -> rusqlite::Result<()> {
        let now = unix(now);
        self.write("the waitlist", |transaction| {
            transaction.execute("DELETE FROM waitlist", [])?;
            let mut insert =
                transaction.prepare("INSERT INTO waitlist (place, member) VALUES (?1, ?2)")?;
            for (place, member) in (0_i64..).zip(&waitlist.queue) {
                insert.execute(params![place, sql_id(*member)])?;
            }
            transaction.execute("DELETE FROM sign_up", [])?;
            if let Some(sign_up) = waitlist.sign_up {
                transaction.execute(
                    "INSERT INTO sign_up (id, channel, message) VALUES (1, ?1, ?2)",
                    params![sql_id(sign_up.channel), sql_id(sign_up.message)],
                )?;
            }
            transaction.execute("DELETE FROM offers", [])?;
            let mut insert = transaction.prepare(
                "INSERT INTO offers (member, uuid, until, dm_channel, dm_message) \
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )?;
            for offer in &waitlist.offers {
                let left = i64::try_from(offer.left.as_secs()).unwrap_or(i64::MAX);
                insert.execute(params![
                    sql_id(offer.member),
                    offer.uuid,
                    now.saturating_add(left),
                    offer.dm.map(|dm| sql_id(dm.channel)),
                    offer.dm.map(|dm| sql_id(dm.message)),
                ])?;
            }
            Ok(())
        })
    }
}
