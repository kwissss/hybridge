use rusqlite::params;

use super::{Store, discord_id, sql_id, time, unix};
use crate::bridge::{Departure, Kick};

impl Store {
    pub(super) fn departures(&self) -> Vec<Departure> {
        self.rows(
            "the departures",
            "SELECT uuid, name, at, officer, kicker, reason FROM departures ORDER BY rowid",
            [],
            |row| {
                let officer = row.get::<_, Option<i64>>(3)?.and_then(discord_id);
                let kick = match (officer, row.get::<_, Option<String>>(4)?) {
                    (Some(officer), _) => Some(Kick::Discord {
                        officer,
                        reason: row.get::<_, Option<String>>(5)?.unwrap_or_default(),
                    }),
                    (None, Some(by)) => Some(Kick::Game { by }),
                    (None, None) => None,
                };
                Ok(Some(Departure {
                    uuid: row.get(0)?,
                    name: row.get(1)?,
                    at: time(row.get(2)?),
                    kick,
                }))
            },
        )
    }

    pub(super) fn save_departures(&self, departures: &[Departure]) {
        self.write("the departures", |transaction| {
            transaction.execute("DELETE FROM departures", [])?;
            for departure in departures {
                let (officer, kicker, reason) = match &departure.kick {
                    Some(Kick::Discord { officer, reason }) => {
                        (Some(sql_id(*officer)), None, Some(reason))
                    }
                    Some(Kick::Game { by }) => (None, Some(by), None),
                    None => (None, None, None),
                };
                transaction.execute(
                    "INSERT INTO departures (uuid, name, at, officer, kicker, reason) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![
                        departure.uuid,
                        departure.name,
                        unix(departure.at),
                        officer,
                        kicker,
                        reason
                    ],
                )?;
            }
            Ok(())
        });
    }
}
