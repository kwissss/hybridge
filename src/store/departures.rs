use rusqlite::params;

use super::{Store, discord_id, sql_id, time, unix};
use crate::bridge::{Departure, Kick};

impl Store {
    pub(super) fn departures(&self) -> Vec<Departure> {
        self.rows(
            "the departures",
            "SELECT uuid, at, kicked, officer, kicker, reason FROM departures ORDER BY rowid",
            [],
            |row| {
                let officer = row.get::<_, Option<i64>>(3)?.and_then(discord_id);
                let kick = match (row.get::<_, bool>(2)?, officer) {
                    (false, _) => None,
                    (true, Some(officer)) => Some(Kick::Discord {
                        officer,
                        reason: row.get::<_, Option<String>>(5)?.unwrap_or_default(),
                    }),
                    (true, None) => Some(Kick::Game { by: row.get(4)? }),
                };
                Ok(Some(Departure {
                    uuid: row.get(0)?,
                    at: time(row.get(1)?),
                    kick,
                }))
            },
        )
    }

    pub(super) fn save_departures(&self, departures: &[Departure]) -> rusqlite::Result<()> {
        self.write("the departures", |transaction| {
            transaction.execute("DELETE FROM departures", [])?;
            let mut insert = transaction.prepare(
                "INSERT INTO departures (uuid, at, kicked, officer, kicker, reason) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )?;
            for departure in departures {
                let (officer, kicker, reason) = match &departure.kick {
                    Some(Kick::Discord { officer, reason }) => {
                        (Some(sql_id(*officer)), None, Some(reason))
                    }
                    Some(Kick::Game { by }) => (None, by.as_ref(), None),
                    None => (None, None, None),
                };
                insert.execute(params![
                    departure.uuid,
                    unix(departure.at),
                    departure.kick.is_some(),
                    officer,
                    kicker,
                    reason
                ])?;
            }
            Ok(())
        })
    }
}
