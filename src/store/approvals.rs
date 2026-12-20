use rusqlite::params;

use super::{ReadError, Store, discord_id, player_uuid, sql_id};
use crate::bridge::{MessageRef, PendingApproval};

impl Store {
    pub(super) fn pending_approvals(&self) -> Result<Vec<PendingApproval>, ReadError> {
        self.rows(
            "the approval requests",
            "SELECT channel, message, officer, command, player_uuid FROM approvals ORDER BY place",
            [],
            |row| {
                let command = row.get(3)?;
                let player_uuid = row.get::<_, Option<String>>(4)?.and_then(player_uuid);
                let post = discord_id(row.get(0)?)
                    .zip(discord_id(row.get(1)?))
                    .map(|(channel, message)| MessageRef { channel, message });
                Ok(post
                    .zip(discord_id(row.get(2)?))
                    .map(|(post, officer)| PendingApproval {
                        post,
                        officer,
                        command,
                        player_uuid,
                    }))
            },
        )
    }

    pub(super) fn save_pending_approvals(
        &self,
        pending: &[PendingApproval],
    ) -> rusqlite::Result<()> {
        self.write("the approval requests", |transaction| {
            transaction.execute("DELETE FROM approvals", [])?;
            let mut insert = transaction.prepare(
                "INSERT INTO approvals (channel, message, officer, command, player_uuid, place) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )?;
            for (place, request) in (0_i64..).zip(pending) {
                insert.execute(params![
                    sql_id(request.post.channel),
                    sql_id(request.post.message),
                    sql_id(request.officer),
                    request.command,
                    request.player_uuid,
                    place
                ])?;
            }
            Ok(())
        })
    }
}
