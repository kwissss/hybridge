use super::{ReadError, Store, player_uuid};
use crate::bridge::{ChipAccount, RowChanges};

impl Store {
    pub(super) fn chips(&self) -> Result<Vec<ChipAccount>, ReadError> {
        self.rows(
            "the chips",
            "SELECT uuid, balance, online_parts, last_daily, streak FROM chips ORDER BY uuid",
            [],
            |row| {
                let uuid = player_uuid(row.get(0)?);
                let balance: i64 = row.get(1)?;
                let (online_parts, last_daily, streak) = (row.get(2)?, row.get(3)?, row.get(4)?);
                Ok(uuid.map(|uuid| ChipAccount {
                    uuid,
                    balance: u64::try_from(balance).unwrap_or_default(),
                    online_parts,
                    last_daily,
                    streak,
                }))
            },
        )
    }

    pub(super) fn save_chips(&self, changes: &RowChanges<ChipAccount>) -> rusqlite::Result<()> {
        self.save_rows(
            "the chips",
            "chips",
            "INSERT INTO chips (uuid, balance, online_parts, last_daily, streak) \
             VALUES (?1, ?2, ?3, ?4, ?5) \
             ON CONFLICT (uuid) DO UPDATE SET balance = excluded.balance, \
             online_parts = excluded.online_parts, last_daily = excluded.last_daily, \
             streak = excluded.streak",
            changes,
            |row| {
                (
                    row.uuid,
                    // SQLite's integers are signed.
                    i64::try_from(row.balance).unwrap_or(i64::MAX),
                    row.online_parts,
                    row.last_daily,
                    row.streak,
                )
            },
        )
    }
}
