use rusqlite::params;

use super::{Store, time, unix};
use crate::bridge::PlayerName;

impl Store {
    pub fn player_names(&self) -> Vec<PlayerName> {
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

    // A name belongs to one player at a time, so an answer replaces an older one for the name.
    pub fn save_player_name(&self, answer: &PlayerName) {
        self.write("a player name", |transaction| {
            transaction.execute(
                "DELETE FROM player_names WHERE name = ?1 COLLATE NOCASE",
                [&answer.name],
            )?;
            transaction.execute(
                "INSERT OR REPLACE INTO player_names (uuid, name, at) VALUES (?1, ?2, ?3)",
                params![answer.uuid, answer.name, unix(answer.at)],
            )?;
            Ok(())
        });
    }
}
