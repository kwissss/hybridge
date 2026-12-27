// The lines of the boards in the game, with names of 16 letters and high numbers. A line that is
// too long would lose its end.
use super::coleweight_top::guild_of_13_named;
use super::dice_rolls::{answers, count, dice_core, dice_kept};
use super::*;

const DAY: Duration = Duration::from_secs(86_400);
// wall(0) is 2023-11-14 at 22:13:20 UTC.
const SINCE_MIDNIGHT: Duration = Duration::from_secs(22 * 3_600 + 13 * 60 + 20);
const NAME: &str = "The Great Winter Coleweight Rush of 2023";

// The line in the game after a command from the bridge channel.
fn in_game(core: &mut Core, command: &str, now: Instant) -> String {
    answers(core, discord("Alice", command), now)
}

// Each member has 10,000.25 for each place from the end.
fn high(times: u32) -> f64 {
    10_000.25 * f64::from(times)
}

fn gains(members: &[PlayerUuid], first: SystemTime) -> Vec<ColeweightGain> {
    let rows = members.iter().zip(1..).flat_map(|(uuid, times)| {
        let row = |at, since, gain| ColeweightGain {
            uuid: *uuid,
            at,
            since,
            gain,
        };
        [
            row(first, None, 0.0),
            row(wall(0), Some(first), high(times)),
        ]
    });
    rows.collect()
}

fn competition(members: &[PlayerUuid], first: SystemTime, days: u32) -> Competition {
    Competition {
        id: 1,
        name: NAME.into(),
        first,
        last: first + DAY * (days - 1),
        sign_up_until: None,
        first_set: first - DAY,
        stage: Stage::Running,
        sign_ups: members.iter().copied().collect(),
        removed_players: [].into(),
        card: None,
        post_due: false,
        line_due: None,
        standings: vec![],
        unread: 0,
    }
}

#[test]
fn the_coleweight_boards_name_five_members_with_the_longest_names() {
    let (mut core, now) = guild_of_13_named("WWWWWWWWWWWWW", |members, kept| {
        for (row, times) in kept.coleweight.profiles.iter_mut().zip(1..) {
            row.weight = high(times);
        }
        kept.coleweight.gains = gains(members, wall(0) - DAY * 29);
    });
    assert_eq!(
        in_game(&mut core, "!cw top", now),
        "Top coleweight, #1 WWWWWWWWWWWWW_13 130,003.25, \
         #2 WWWWWWWWWWWWW_12 120,003, \
         #3 WWWWWWWWWWWWW_11 110,002.75, \
         #4 WWWWWWWWWWWWW_10 100,002.5, \
         #5 WWWWWWWWWWWWW_09 90,002.25"
    );
    let later = now + Duration::from_secs(10);
    assert_eq!(
        in_game(&mut core, "!cw month", later),
        "Top coleweight (30d), #1 WWWWWWWWWWWWW_13 +130,003.25 (29d), \
         #2 WWWWWWWWWWWWW_12 +120,003 (29d), \
         #3 WWWWWWWWWWWWW_11 +110,002.75 (29d), \
         #4 WWWWWWWWWWWWW_10 +100,002.5 (29d), \
         #5 WWWWWWWWWWWWW_09 +90,002.25 (29d)"
    );
}

#[test]
fn a_running_competition_names_five_members_and_its_result_three() {
    let midnight = wall(0) - SINCE_MIDNIGHT;
    let (mut core, now) = guild_of_13_named("WWWWWWWWWWWWW", |members, kept| {
        kept.coleweight.gains = gains(members, midnight);
        kept.competitions = vec![competition(members, midnight, 30)];
    });
    assert_eq!(
        in_game(&mut core, "!comp", now),
        "The Great Winter Coleweight Rush of 2023, \
         #1 WWWWWWWWWWWWW_13 +130,003.25, \
         #2 WWWWWWWWWWWWW_12 +120,003, \
         #3 WWWWWWWWWWWWW_11 +110,002.75, \
         #4 WWWWWWWWWWWWW_10 +100,002.5, \
         #5 WWWWWWWWWWWWW_09 +90,002.25, ends in 29d 1h"
    );
    let (mut core, now) = guild_of_13_named("WWWWWWWWWWWWW", |members, kept| {
        kept.competitions = vec![Competition {
            stage: Stage::Ended,
            standings: members.iter().copied().zip((1..).map(high)).collect(),
            unread: 125,
            ..competition(members, midnight - DAY * 3, 2)
        }];
    });
    assert_eq!(
        in_game(&mut core, "!comp", now),
        "The Great Winter Coleweight Rush of 2023 is over, \
         #1 WWWWWWWWWWWWW_13 +130,003.25, \
         #2 WWWWWWWWWWWWW_12 +120,003, \
         #3 WWWWWWWWWWWWW_11 +110,002.75. \
         Hybridge couldn't read 125 members at the end, so their last good reads count."
    );
}

#[test]
fn the_dice_board_names_five_players_with_the_longest_names() {
    let names: Vec<String> = (1..=6).map(|n| format!("WWWWWWWWWWWWW_{n:02}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let rows = (names.iter().zip(0..))
        .map(|(name, more)| count(name, Dice::High, 15_001 + more * 100, 0))
        .collect();
    let (mut core, now) = dice_core(&names, dice_kept(&names, rows), &[]);
    assert_eq!(
        in_game(&mut core, "!dice top", now),
        "Top dice profit, \
         #1 WWWWWWWWWWWWW_01 down 100B, \
         #2 WWWWWWWWWWWWW_02 down 100.7B, \
         #3 WWWWWWWWWWWWW_03 down 101.3B, \
         #4 WWWWWWWWWWWWW_04 down 102B, \
         #5 WWWWWWWWWWWWW_05 down 102.7B, everyone down 610B"
    );
}
