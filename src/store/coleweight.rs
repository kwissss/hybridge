use std::time::SystemTime;

use rusqlite::params;

use super::{ReadError, Store, player_uuid, time, unix};
use crate::bridge::{
    CheckedPlace, ColeweightChange, ColeweightGain, ColeweightHistory, HISTORY_KEPT, ProfileWeight,
};

// What a row of the gains and a competition count. No other measure is stored yet.
pub(super) const MEASURE: &str = "coleweight";

impl Store {
    pub(super) fn coleweight(&self) -> Result<ColeweightHistory, ReadError> {
        let round = self.single(
            "the last coleweight round",
            "SELECT at, costs FROM coleweight_round",
            |row| Ok((row.get::<_, Option<i64>>(0)?, row.get(1)?)),
        )?;
        let (at, costs) = round.unwrap_or_default();
        Ok(ColeweightHistory {
            last_round: at.map(time),
            costs,
            profiles: self.rows(
                "the coleweight of each profile",
                "SELECT uuid, profile, weight, at FROM coleweight_profiles ORDER BY uuid, profile",
                [],
                |row| {
                    let (profile, weight, at) = (row.get(1)?, row.get(2)?, time(row.get(3)?));
                    Ok(player_uuid(row.get(0)?).map(|uuid| ProfileWeight {
                        uuid,
                        profile,
                        weight,
                        at,
                    }))
                },
            )?,
            gains: self.rows(
                "the coleweight gains",
                "SELECT uuid, at, since, gain FROM gains WHERE measure = ?1 ORDER BY uuid, at",
                [MEASURE],
                |row| {
                    let since: Option<i64> = row.get(2)?;
                    let (at, since, gain) = (time(row.get(1)?), since.map(time), row.get(3)?);
                    Ok(player_uuid(row.get(0)?).map(|uuid| ColeweightGain {
                        uuid,
                        at,
                        since,
                        gain,
                    }))
                },
            )?,
            places: self.rows(
                "the coleweight places",
                "SELECT uuid, at, place FROM coleweight_places ORDER BY uuid",
                [],
                |row| {
                    let (at, place) = (time(row.get(1)?), row.get(2)?);
                    Ok(player_uuid(row.get(0)?).map(|uuid| CheckedPlace { uuid, at, place }))
                },
            )?,
        })
    }

    pub(super) fn save_coleweight(
        &self,
        change: &ColeweightChange,
        now: SystemTime,
    ) -> rusqlite::Result<()> {
        self.write("the coleweight history", |transaction| match change {
            ColeweightChange::Started(at) => {
                transaction.execute(
                    "INSERT INTO coleweight_round (id, at) VALUES (1, ?1) \
                     ON CONFLICT (id) DO UPDATE SET at = excluded.at",
                    [at.map(unix)],
                )?;
                Ok(())
            }
            ColeweightChange::Places(places) => {
                transaction.execute("DELETE FROM coleweight_places", [])?;
                let mut insert = transaction.prepare(
                    "INSERT INTO coleweight_places (uuid, at, place) VALUES (?1, ?2, ?3)",
                )?;
                for row in places {
                    insert.execute(params![row.uuid, unix(row.at), row.place])?;
                }
                Ok(())
            }
            ColeweightChange::Counted {
                costs,
                profiles,
                gains,
            } => {
                transaction.execute(
                    "INSERT INTO coleweight_round (id, costs) VALUES (1, ?1) \
                     ON CONFLICT (id) DO UPDATE SET costs = excluded.costs",
                    [costs],
                )?;
                transaction.execute("DELETE FROM coleweight_profiles", [])?;
                let mut insert = transaction.prepare(
                    "INSERT INTO coleweight_profiles (uuid, profile, weight, at) \
                     VALUES (?1, ?2, ?3, ?4)",
                )?;
                for row in profiles {
                    insert.execute(params![row.uuid, row.profile, row.weight, unix(row.at)])?;
                }
                let mut insert = transaction.prepare(
                    "INSERT OR REPLACE INTO gains (uuid, measure, at, since, gain) \
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                )?;
                for row in gains {
                    let since = row.since.map(unix);
                    insert.execute(params![row.uuid, MEASURE, unix(row.at), since, row.gain])?;
                }
                transaction.execute(
                    "DELETE FROM gains WHERE at < ?1",
                    [unix(now - HISTORY_KEPT)],
                )?;
                Ok(())
            }
            ColeweightChange::Forgotten(players) => {
                for table in ["coleweight_profiles", "gains"] {
                    let mut delete =
                        transaction.prepare(&format!("DELETE FROM {table} WHERE uuid = ?1"))?;
                    for uuid in players {
                        delete.execute([uuid])?;
                    }
                }
                Ok(())
            }
        })
    }
}
