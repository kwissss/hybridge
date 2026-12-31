use rusqlite::params;

use super::{ReadError, Store, player_uuid};
use crate::bridge::{KeptGuild, NewGuild};

impl Store {
    pub(super) fn kept_guild(&self) -> Result<Option<KeptGuild>, ReadError> {
        let guild = self.single(
            "the kept guild",
            "SELECT name, new_guild, confirmed FROM kept_guild",
            |row| {
                let new: Option<String> = row.get(1)?;
                let confirmed = row.get(2)?;
                Ok(KeptGuild {
                    name: row.get(0)?,
                    members: vec![],
                    question: new.map(|name| NewGuild { name, confirmed }),
                })
            },
        )?;
        let members = self.rows(
            "the members of the kept guild",
            "SELECT uuid, rank FROM kept_guild_members ORDER BY uuid",
            [],
            |row| {
                let rank: Option<String> = row.get(1)?;
                Ok(player_uuid(row.get(0)?).map(|uuid| (uuid, rank.map(Into::into))))
            },
        )?;
        Ok(guild.map(|guild| KeptGuild { members, ..guild }))
    }

    pub(super) fn save_kept_guild(&self, guild: Option<&KeptGuild>) -> rusqlite::Result<()> {
        self.write("the kept guild", |transaction| {
            transaction.execute("DELETE FROM kept_guild", [])?;
            transaction.execute("DELETE FROM kept_guild_members", [])?;
            let Some(guild) = guild else {
                return Ok(());
            };
            let new = guild.question.as_ref();
            transaction.execute(
                "INSERT INTO kept_guild (id, name, new_guild, confirmed) VALUES (1, ?1, ?2, ?3)",
                params![
                    guild.name,
                    new.map(|new| &new.name),
                    new.is_some_and(|new| new.confirmed)
                ],
            )?;
            let mut insert = transaction
                .prepare("INSERT INTO kept_guild_members (uuid, rank) VALUES (?1, ?2)")?;
            for (uuid, rank) in &guild.members {
                insert.execute(params![uuid, rank.as_ref().map(|rank| rank.as_str())])?;
            }
            Ok(())
        })
    }
}
