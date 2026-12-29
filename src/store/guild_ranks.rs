use rusqlite::params;

use super::{ReadError, Store};
use crate::bridge::NamedRanks;

impl Store {
    pub(super) fn guild_ranks(&self) -> Result<NamedRanks, ReadError> {
        let rows: Vec<(String, String)> = self.rows(
            "the guild's ranks",
            "SELECT guild, rank FROM guild_ranks ORDER BY place",
            [],
            |row| Ok(Some((row.get(0)?, row.get(1)?))),
        )?;
        let mut named = NamedRanks::default();
        for (guild, rank) in rows {
            named.guild = guild;
            named.ranks.push(rank.into());
        }
        Ok(named)
    }

    pub(super) fn save_guild_ranks(&self, named: &NamedRanks) -> rusqlite::Result<()> {
        self.write("the guild's ranks", |transaction| {
            transaction.execute("DELETE FROM guild_ranks", [])?;
            let mut insert = transaction
                .prepare("INSERT INTO guild_ranks (place, guild, rank) VALUES (?1, ?2, ?3)")?;
            for (place, rank) in (0_i64..).zip(&named.ranks) {
                insert.execute(params![place, named.guild, rank.as_str()])?;
            }
            Ok(())
        })
    }
}
