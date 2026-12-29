use super::dice_rolls::{answers, count, dice_core, dice_kept, side};
use super::fun::{numbers, steve_types};
use super::player_links::directory_knows;
use super::restarts::Folder;
use super::*;
use crate::store::Store;
use Dice::{High, Normal};

const MEMBERS: [&str; 2] = ["Steve", "Alex"];

fn command(dice: Dice) -> &'static str {
    match dice {
        Normal => "!dice",
        High => "!dice high",
    }
}

// Alex leads by far, so no 6 of Steve takes the lead.
fn below_alex(mut rows: Vec<DiceCount>) -> Kept {
    rows.push(count("Alex", High, 100, 100));
    dice_kept(&MEMBERS, rows)
}

// Steve's rolls, in order, and their lines.
fn assert_lines(kept: Kept, rolls: &[(Dice, u32, &str)]) {
    let script: Vec<_> = (rolls.iter())
        .flat_map(|(dice, rolled, _)| side(*dice, *rolled))
        .collect();
    let (mut core, now) = dice_core(&MEMBERS, kept, &script);
    for (index, (dice, rolled, line)) in (0_u32..).zip(rolls) {
        let at = now + Duration::from_secs(60) * index;
        assert_eq!(
            answers(&mut core, steve_types(command(*dice)), at),
            format!("Steve rolled a {rolled} on the {line}"),
            "roll {index}"
        );
    }
}

#[test]
fn each_6_says_how_it_came_and_each_dice_has_its_own_win_streak() {
    let normal_loss = "Archfiend Dice, -80 health.";
    let high_loss = "High Class Archfiend Dice, -200 health.";
    assert_lines(
        below_alex(vec![]),
        &[
            (
                Normal,
                6,
                "Archfiend Dice and won 15M coins, on their first roll ever!",
            ),
            (
                High,
                6,
                "High Class Archfiend Dice and won 100M coins, on their first try!",
            ),
            (Normal, 6, "Archfiend Dice and won 15M coins, back-to-back!"),
            (High, 2, high_loss),
            (
                Normal,
                6,
                "Archfiend Dice and won 15M coins, back-to-back-to-back!",
            ),
            (Normal, 6, "Archfiend Dice and won 15M coins, 4 in a row!"),
            (Normal, 6, "Archfiend Dice and won 15M coins, 5 in a row!"),
            (Normal, 2, normal_loss),
            (
                Normal,
                6,
                "Archfiend Dice and won 15M coins, after 1 roll without one!",
            ),
            (High, 2, high_loss),
            (
                High,
                6,
                "High Class Archfiend Dice and won 100M coins, after 2 rolls without one!",
            ),
        ],
    );
    assert_lines(
        below_alex(vec![]),
        &[
            (
                High,
                6,
                "High Class Archfiend Dice and won 100M coins, on their first roll ever!",
            ),
            (Normal, 2, normal_loss),
            (
                High,
                6,
                "High Class Archfiend Dice and won 100M coins, back-to-back!",
            ),
            (
                High,
                6,
                "High Class Archfiend Dice and won 100M coins, back-to-back-to-back!",
            ),
            (
                High,
                6,
                "High Class Archfiend Dice and won 100M coins, 4 in a row!",
            ),
            (
                High,
                6,
                "High Class Archfiend Dice and won 100M coins, 5 in a row!",
            ),
            (High, 2, high_loss),
            (
                High,
                6,
                "High Class Archfiend Dice and won 100M coins, after 1 roll without one!",
            ),
        ],
    );
    assert_lines(
        below_alex(vec![]),
        &[
            (High, 2, high_loss),
            (
                Normal,
                6,
                "Archfiend Dice and won 15M coins, on their first try!",
            ),
        ],
    );
}

#[test]
fn a_7_counts_the_dyes_and_rolls_on_both_dice_and_continues_a_win_streak() {
    assert_lines(
        below_alex(vec![]),
        &[
            (
                Normal,
                7,
                "Archfiend Dice and won their first Archfiend Dye on their first roll ever!",
            ),
            (Normal, 6, "Archfiend Dice and won 15M coins, back-to-back!"),
            (
                Normal,
                7,
                "Archfiend Dice and won their 2nd Archfiend Dye after 3 rolls, back-to-back-to-back!",
            ),
            (
                High,
                7,
                "High Class Archfiend Dice and won their 3rd Archfiend Dye after 4 rolls!",
            ),
            (
                Normal,
                7,
                "Archfiend Dice and won their 4th Archfiend Dye after 5 rolls, 4 in a row!",
            ),
        ],
    );
    let after_a_6 = DiceCount {
        longest_dry: 1_023,
        win_streak: 1,
        longest_win_streak: 1,
        ..count("Steve", Normal, 1_024, 1)
    };
    assert_lines(
        below_alex(vec![after_a_6]),
        &[(
            Normal,
            7,
            "Archfiend Dice and won their first Archfiend Dye after 1,025 rolls, back-to-back!",
        )],
    );
}

#[test]
fn a_7_in_a_dry_streak_names_no_streak_and_gives_the_dye_its_ending() {
    for (dyes, dye) in [
        (0, "first"),
        (1, "2nd"),
        (2, "3rd"),
        (3, "4th"),
        (10, "11th"),
        (11, "12th"),
        (12, "13th"),
        (20, "21st"),
        (21, "22nd"),
        (110, "111th"),
        (1_000, "1,001st"),
    ] {
        // The dyes came first, on the High Class dice, and a dry streak runs on both.
        let high = DiceCount {
            sevens: dyes,
            dry: 2_000,
            longest_dry: 2_000,
            longest_win_streak: dyes,
            ..count("Steve", High, 2_000 + dyes, 0)
        };
        let normal = DiceCount {
            dry: 1_409 - dyes,
            longest_dry: 1_409 - dyes,
            ..count("Steve", Normal, 1_409 - dyes, 0)
        };
        let line = format!("Archfiend Dice and won their {dye} Archfiend Dye after 3,410 rolls!");
        assert_lines(below_alex(vec![high, normal]), &[(Normal, 7, &line)]);
    }
}

#[test]
fn a_new_lead_comes_after_the_text_of_the_win() {
    let won_once = |player, dry| DiceCount {
        dry,
        longest_dry: 19 - dry,
        win_streak: u32::from(dry == 0),
        longest_win_streak: 1,
        ..count(player, Normal, 20, 1)
    };
    for (dry, how) in [(7, "after 7 rolls without one"), (0, "back-to-back")] {
        let rows = vec![won_once("Steve", dry), won_once("Alex", 5)];
        let line =
            format!("Archfiend Dice and won 15M coins, {how}, and now leads the dice board!");
        assert_lines(dice_kept(&MEMBERS, rows), &[(Normal, 6, &line)]);
    }
}

#[test]
fn the_win_streaks_are_right_after_a_restart() {
    let folder = Folder::new("dice-wins");
    let database = folder.0.join("hybridge.db");
    // The side of each roll, then the current and the longest win streak after it.
    for (rolled, win_streak, longest_win_streak) in [
        (3, 0, 0),
        (6, 1, 1),
        (7, 2, 2),
        (6, 3, 3),
        (5, 0, 3),
        (7, 1, 3),
        (6, 2, 3),
    ] {
        // Each roll comes after a restart.
        let store = Store::open(&database).unwrap();
        let kept = Kept {
            player_names: directory_knows(&["Steve"]),
            ..store.kept(wall(0)).unwrap()
        };
        let (mut core, now) = settled_core_with((settings(), kept, numbers(&side(High, rolled))));
        for action in core.handle(steve_types("!dice high"), now) {
            if let Action::Save(part) = action {
                store.save(&part, wall(0)).unwrap();
            }
        }
        let [row] = &store.kept(wall(0)).unwrap().dice_stats[..] else {
            panic!("one row");
        };
        assert_eq!(
            (row.win_streak, row.longest_win_streak),
            (win_streak, longest_win_streak),
            "{row:?}"
        );
    }
}
