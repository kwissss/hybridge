use std::num::NonZeroU64;

use rusqlite::params;

use super::{ReadError, Store, discord_id, sql_id, time, unix};
use crate::bridge::{Art, HeadArt};

impl Store {
    pub(super) fn mark_art(&self) -> Result<Vec<(NonZeroU64, Art)>, ReadError> {
        self.rows(
            "the art of the marks",
            "SELECT emoji, art FROM mark_art ORDER BY emoji",
            [],
            |row| {
                let art: String = row.get(1)?;
                Ok(discord_id(row.get(0)?).map(|emoji| (emoji, Art::from(art))))
            },
        )
    }

    pub(super) fn save_mark_art(&self, marks: &[(NonZeroU64, Art)]) -> rusqlite::Result<()> {
        self.write("the art of the marks", |transaction| {
            transaction.execute("DELETE FROM mark_art", [])?;
            let mut insert =
                transaction.prepare("INSERT INTO mark_art (emoji, art) VALUES (?1, ?2)")?;
            for (emoji, art) in marks {
                insert.execute(params![sql_id(*emoji), art.as_str()])?;
            }
            Ok(())
        })
    }

    pub(super) fn head_art(&self) -> Result<Vec<HeadArt>, ReadError> {
        self.rows(
            "the art of the head emojis",
            "SELECT emoji, art, checked FROM head_art ORDER BY emoji",
            [],
            |row| {
                let art: String = row.get(1)?;
                let (art, checked) = (Art::from(art), time(row.get(2)?));
                Ok(discord_id(row.get(0)?).map(|emoji| HeadArt {
                    emoji,
                    art,
                    checked,
                }))
            },
        )
    }

    pub(super) fn save_head_art(&self, heads: &[HeadArt]) -> rusqlite::Result<()> {
        self.write("the art of the head emojis", |transaction| {
            transaction.execute("DELETE FROM head_art", [])?;
            let mut insert = transaction
                .prepare("INSERT INTO head_art (emoji, art, checked) VALUES (?1, ?2, ?3)")?;
            for head in heads {
                insert.execute(params![
                    sql_id(head.emoji),
                    head.art.as_str(),
                    unix(head.checked)
                ])?;
            }
            Ok(())
        })
    }
}
