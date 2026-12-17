use std::time::{Duration, UNIX_EPOCH};

use rusqlite::params;

use super::{Store, discord_id, sql_id, unix};
use crate::bridge::{Departure, Kick};

impl Store {
    pub fn departures(&self) -> Vec<Departure> {
        self.rows(
            "the departures",
            "SELECT uuid, name, at, officer, kicker, reason FROM departures ORDER BY rowid",
            [],
            |row| {
                let at = u64::try_from(row.get::<_, i64>(2)?).unwrap_or_default();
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
                    at: UNIX_EPOCH + Duration::from_secs(at),
                    kick,
                }))
            },
        )
    }

    pub fn save_departure(&self, departure: &Departure) {
        let (officer, kicker, reason) = match &departure.kick {
            Some(Kick::Discord { officer, reason }) => (Some(sql_id(*officer)), None, Some(reason)),
            Some(Kick::Game { by }) => (None, Some(by), None),
            None => (None, None, None),
        };
        self.write("a departure", |transaction| {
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
            Ok(())
        });
    }
}
