use super::{ReadError, Store, player_uuid};
use crate::bridge::{Dice, DiceCount, RowChanges};

impl Store {
    pub(super) fn dice_stats(&self) -> Result<Vec<DiceCount>, ReadError> {
        self.rows(
            "the dice stats",
            "SELECT uuid, dice, rolls, sixes, sevens, dry, longest_dry, win_streak, \
             longest_win_streak FROM dice_stats ORDER BY uuid, dice",
            [],
            |row| {
                let uuid = player_uuid(row.get(0)?);
                let dice = Dice::from_name(&row.get::<_, String>(1)?);
                let [
                    rolls,
                    sixes,
                    sevens,
                    dry,
                    longest_dry,
                    win_streak,
                    longest_win_streak,
                ] = [
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                    row.get(6)?,
                    row.get(7)?,
                    row.get(8)?,
                ];
                Ok(uuid.zip(dice).map(|(uuid, dice)| DiceCount {
                    uuid,
                    dice,
                    rolls,
                    sixes,
                    sevens,
                    dry,
                    longest_dry,
                    win_streak,
                    longest_win_streak,
                }))
            },
        )
    }

    pub(super) fn save_dice_stats(&self, changes: &RowChanges<DiceCount>) -> rusqlite::Result<()> {
        self.save_rows(
            "the dice stats",
            "dice_stats",
            "INSERT INTO dice_stats (uuid, dice, rolls, sixes, sevens, dry, longest_dry, \
             win_streak, longest_win_streak) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9) \
             ON CONFLICT (uuid, dice) DO UPDATE SET rolls = excluded.rolls, \
             sixes = excluded.sixes, sevens = excluded.sevens, dry = excluded.dry, \
             longest_dry = excluded.longest_dry, win_streak = excluded.win_streak, \
             longest_win_streak = excluded.longest_win_streak",
            changes,
            |row| {
                (
                    row.uuid,
                    row.dice.name(),
                    row.rolls,
                    row.sixes,
                    row.sevens,
                    row.dry,
                    row.longest_dry,
                    row.win_streak,
                    row.longest_win_streak,
                )
            },
        )
    }
}
