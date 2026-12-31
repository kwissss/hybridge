use std::collections::{BTreeSet, HashMap};
use std::num::NonZeroU64;

use rusqlite::{Transaction, params};

use super::{ReadError, Store, discord_id, player_uuid, sql_id};
use crate::bridge::PlayerUuid;

// The tables of the Discord accounts that a ban or a mute holds for.
pub(super) const OF_BANS: &str = "ban_accounts";
pub(super) const OF_MUTES: &str = "mute_accounts";

impl Store {
    pub(super) fn linked_accounts(
        &self,
        table: &'static str,
    ) -> Result<HashMap<PlayerUuid, BTreeSet<NonZeroU64>>, ReadError> {
        let sql = format!("SELECT uuid, discord FROM {table}");
        let rows = self.rows(table, &sql, [], |row| {
            Ok(player_uuid(row.get(0)?).zip(discord_id(row.get(1)?)))
        })?;
        let mut accounts: HashMap<_, BTreeSet<_>> = HashMap::new();
        for (uuid, account) in rows {
            accounts.entry(uuid).or_default().insert(account);
        }
        Ok(accounts)
    }
}

// In the transaction of the ban or the mute, so that no crash parts them.
pub(super) fn save_linked_accounts<'a>(
    transaction: &Transaction<'_>,
    table: &str,
    accounts: impl Iterator<Item = (PlayerUuid, &'a BTreeSet<NonZeroU64>)>,
) -> rusqlite::Result<()> {
    transaction.execute(&format!("DELETE FROM {table}"), [])?;
    let mut insert = transaction.prepare(&format!(
        "INSERT INTO {table} (uuid, discord) VALUES (?1, ?2)"
    ))?;
    for (uuid, accounts) in accounts {
        for account in accounts {
            insert.execute(params![uuid, sql_id(*account)])?;
        }
    }
    Ok(())
}
