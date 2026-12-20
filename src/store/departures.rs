use rusqlite::params;

use super::{ReadError, Store, discord_id, player_uuid, sql_id, time, unix};
use crate::bridge::{Departure, Kick};

impl Store {
    pub(super) fn departures(&self) -> Result<Vec<Departure>, ReadError> {
        self.rows(
            "the departures",
            "SELECT uuid, at, kicked, officer, kicker, reason FROM departures ORDER BY place",
            [],
            |row| {
                let officer = row.get::<_, Option<i64>>(3)?.and_then(discord_id);
                let kick = match (row.get::<_, bool>(2)?, officer) {
                    (false, _) => None,
                    (true, Some(officer)) => Some(Kick::Discord {
                        officer,
                        reason: row.get::<_, Option<String>>(5)?.unwrap_or_default(),
                    }),
                    (true, None) => Some(Kick::Game {
                        by: row.get::<_, Option<String>>(4)?.and_then(player_uuid),
                    }),
                };
                let at = time(row.get(1)?);
                Ok(player_uuid(row.get(0)?).map(|uuid| Departure { uuid, at, kick }))
            },
        )
    }

    pub(super) fn save_departures(&self, departures: &[Departure]) -> rusqlite::Result<()> {
        self.write("the departures", |transaction| {
            transaction.execute("DELETE FROM departures", [])?;
            let mut insert = transaction.prepare(
                "INSERT INTO departures (uuid, at, kicked, officer, kicker, reason, place) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            )?;
            for (place, departure) in (0_i64..).zip(departures) {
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
                    reason,
                    place
                ])?;
            }
            Ok(())
        })
    }
}
