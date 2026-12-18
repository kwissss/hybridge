use rusqlite::params;

use super::{Store, time, unix};
use crate::bridge::PlayerName;

impl Store {
    pub(super) fn player_names(&self) -> Vec<PlayerName> {
        self.rows(
            "the player names",
            "SELECT uuid, name, at FROM player_names ORDER BY at",
            [],
            |row| {
                Ok(Some(PlayerName {
                    uuid: row.get(0)?,
                    name: row.get(1)?,
                    at: time(row.get(2)?),
                }))
            },
        )
    }

    pub(super) fn save_player_names(&self, answers: &[PlayerName]) -> rusqlite::Result<()> {
        self.write("the player names", |transaction| {
            transaction.execute("DELETE FROM player_names", [])?;
            let mut insert = transaction.prepare(
                "INSERT OR REPLACE INTO player_names (uuid, name, at) VALUES (?1, ?2, ?3)",
            )?;
            for answer in answers {
                insert.execute(params![answer.uuid, answer.name, unix(answer.at)])?;
            }
            Ok(())
        })
    }
}
