use rusqlite::params;

use super::{ReadError, Store, player_uuid, time, unix};
use crate::bridge::JoinLink;

impl Store {
    pub(super) fn join_links(&self) -> Result<Vec<JoinLink>, ReadError> {
        self.rows(
            "join links",
            "SELECT uuid, username, until FROM join_links ORDER BY until, uuid",
            [],
            |row| {
                let (username, until) = (row.get(1)?, time(row.get(2)?));
                Ok(player_uuid(row.get(0)?).map(|uuid| JoinLink {
                    uuid,
                    username,
                    until,
                }))
            },
        )
    }

    pub(super) fn save_join_links(&self, links: &[JoinLink]) -> rusqlite::Result<()> {
        self.write("join links", |transaction| {
            transaction.execute("DELETE FROM join_links", [])?;
            let mut insert = transaction
                .prepare("INSERT INTO join_links (uuid, username, until) VALUES (?1, ?2, ?3)")?;
            for link in links {
                insert.execute(params![link.uuid, link.username, unix(link.until)])?;
            }
            Ok(())
        })
    }
}
