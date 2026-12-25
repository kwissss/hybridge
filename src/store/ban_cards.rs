use rusqlite::params;

use super::{ReadError, Store, discord_id, player_uuid, sql_id};
use crate::bridge::{BanCard, MessageRef};

impl Store {
    pub(super) fn ban_cards(&self) -> Result<Vec<BanCard>, ReadError> {
        self.rows(
            "the ban cards",
            "SELECT uuid, channel, message FROM ban_cards ORDER BY uuid",
            [],
            |row| {
                let post = discord_id(row.get(1)?)
                    .zip(discord_id(row.get(2)?))
                    .map(|(channel, message)| MessageRef { channel, message });
                Ok(player_uuid(row.get(0)?)
                    .zip(post)
                    .map(|(uuid, post)| BanCard { uuid, post }))
            },
        )
    }

    pub(super) fn save_ban_cards(&self, cards: &[BanCard]) -> rusqlite::Result<()> {
        self.write("the ban cards", |transaction| {
            transaction.execute("DELETE FROM ban_cards", [])?;
            let mut insert = transaction
                .prepare("INSERT INTO ban_cards (uuid, channel, message) VALUES (?1, ?2, ?3)")?;
            for card in cards {
                insert.execute(params![
                    card.uuid,
                    sql_id(card.post.channel),
                    sql_id(card.post.message)
                ])?;
            }
            Ok(())
        })
    }
}
