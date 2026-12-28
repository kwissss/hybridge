use super::migration_tests::database_at;
use super::tests::{Folder, kept};
use super::*;
use crate::bridge::tests::{ALEX, POLARBLUNK, STEVE};
use crate::bridge::{Dice, DiceCount};

#[test]
fn a_database_of_version_13_keeps_its_dice_stats_and_starts_the_win_streaks() {
    let folder = Folder::new("migrate-win-streaks");
    let connection = database_at(&folder, 13);
    // Rolls, sixes, sevens, dry, and longest_dry, then the win streaks that they start with.
    let rows: [(_, _, [u32; 5], [u32; 2]); 6] = [
        // A 6 or a 7 was the last roll.
        (ALEX, Dice::High, [40, 3, 0, 0, 21], [1, 1]),
        (ALEX, Dice::Normal, [9, 0, 1, 0, 8], [1, 1]),
        // A dry streak runs after a win.
        (POLARBLUNK, Dice::High, [50, 2, 1, 6, 30], [0, 1]),
        (POLARBLUNK, Dice::Normal, [70, 0, 1, 7, 62], [0, 1]),
        // No win yet.
        (STEVE, Dice::High, [12, 0, 0, 12, 12], [0, 0]),
        (STEVE, Dice::Normal, [0, 0, 0, 0, 0], [0, 0]),
    ];
    for (uuid, dice, counts, _) in rows {
        let [rolls, sixes, sevens, dry, longest_dry] = counts;
        connection
            .execute(
                "INSERT INTO dice_stats (uuid, dice, rolls, sixes, sevens, dry, longest_dry)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                (uuid, dice.name(), rolls, sixes, sevens, dry, longest_dry),
            )
            .unwrap();
    }
    drop(connection);
    let store = Store::open(&folder.database()).unwrap();
    let found = kept(&store).dice_stats;
    assert_eq!(found.len(), rows.len());
    for (uuid, dice, counts, streaks) in rows {
        let [rolls, sixes, sevens, dry, longest_dry] = counts;
        let [win_streak, longest_win_streak] = streaks;
        let expected = DiceCount {
            uuid,
            dice,
            rolls,
            sixes,
            sevens,
            dry,
            longest_dry,
            win_streak,
            longest_win_streak,
        };
        assert!(found.contains(&expected), "{expected:?} in {found:?}");
    }
}
