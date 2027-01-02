// The lines of the boards in the game, with names of 16 letters and high numbers. A line that is
// too long would lose its end.
use super::coleweight_top::guild_of_13_named;
use super::dice_rolls::{answers, count, dice_core, dice_kept};
use super::repeat_endings::tries_of;
use super::*;

pub(super) const DAY: Duration = Duration::from_secs(86_400);
// wall(0) is 2023-11-14 at 22:13:20 UTC.
pub(super) const SINCE_MIDNIGHT: Duration = Duration::from_secs(22 * 3_600 + 13 * 60 + 20);
const NAME: &str = "The Great Winter Coleweight Rush of 2023";

pub(super) fn longest_name(index: u32) -> String {
    format!("WWWWWWWWWWWWW_{index:02}")
}

// The line in the game after a command from the bridge channel.
fn in_game(core: &mut Core, command: &str, now: Instant) -> String {
    answers(core, discord("Alice", command), now)
}

// Each member has 10,000.25 for each place from the end.
pub(super) fn high(times: u32) -> f64 {
    10_000.25 * f64::from(times)
}

pub(super) fn gains(members: &[PlayerUuid], first: SystemTime) -> Vec<ColeweightGain> {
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

pub(super) fn competition(members: &[PlayerUuid], first: SystemTime, days: u32) -> Competition {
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
    let (mut core, now) = guild_of_13_named(longest_name, |members, kept| {
        for (row, times) in kept.coleweight.profiles.iter_mut().zip(1..) {
            row.weight = high(times);
        }
        kept.coleweight.gains = gains(members, wall(0) - DAY * 29);
    });
    assert_eq!(
        in_game(&mut core, "!cw top", now),
        "Top Coleweight, #1 WWWWWWWWWWWWW_13 130,003.25, \
         #2 WWWWWWWWWWWWW_12 120,003, \
         #3 WWWWWWWWWWWWW_11 110,002.75, \
         #4 WWWWWWWWWWWWW_10 100,002.5, \
         #5 WWWWWWWWWWWWW_09 90,002.25"
    );
    let later = now + Duration::from_secs(10);
    assert_eq!(
        in_game(&mut core, "!cw month", later),
        "Top Coleweight (30d), #1 WWWWWWWWWWWWW_13 +130,003.25 (29d), \
         #2 WWWWWWWWWWWWW_12 +120,003 (29d), \
         #3 WWWWWWWWWWWWW_11 +110,002.75 (29d), \
         #4 WWWWWWWWWWWWW_10 +100,002.5 (29d), \
         #5 WWWWWWWWWWWWW_09 +90,002.25 (29d)"
    );
}

#[test]
fn the_result_of_a_competition_names_three_members() {
    let midnight = wall(0) - SINCE_MIDNIGHT;
    let (mut core, now) = guild_of_13_named(longest_name, |members, kept| {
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
         Hybridge couldn't read 125 members at the end."
    );
}

// A guild with the result of a competition of this name, whose 13 members have these gains.
pub(super) fn ended(name: &str, gain: impl Fn(u32) -> f64, unread: u32) -> (Core, Instant) {
    let midnight = wall(0) - SINCE_MIDNIGHT;
    guild_of_13_named(longest_name, |members, kept| {
        kept.competitions = vec![Competition {
            name: name.into(),
            stage: Stage::Ended,
            standings: members.iter().copied().zip((1..).map(gain)).collect(),
            unread,
            ..competition(members, midnight - DAY * 3, 2)
        }];
    })
}

// The number of dots in the ending of the second try comes from the length of the line.
fn assert_whole_twice((mut core, now): (Core, Instant), text: &str, dots: usize) {
    let tries = tries_of(&mut core, line("Guild > WWWWWWWWWWWWW_13: !comp"), now);
    let again = format!("gc {text} {}", ".".repeat(dots));
    assert_eq!(tries, [format!("gc {text}"), again]);
}

#[test]
fn the_result_of_a_competition_is_whole_with_any_name_also_on_the_second_try() {
    let three = "#1 WWWWWWWWWWWWW_13 +130,003.25, #2 WWWWWWWWWWWWW_12 +120,003, \
                 #3 WWWWWWWWWWWWW_11 +110,002.75";
    let two = "#1 WWWWWWWWWWWWW_13 +130,003.25, #2 WWWWWWWWWWWWW_12 +120,003";
    let one = "#1 WWWWWWWWWWWWW_13 +130,003.25";
    let noted = format!("{three}. Hybridge couldn't read 125 members at the end.");
    for (name, result, dots) in [
        ("Winter Rush", noted.as_str(), 31),
        (NAME, noted.as_str(), 36),
        (&"冬".repeat(40), three, 27),
        (&"🎄".repeat(35), two, 21),
        (&"🎄".repeat(40), one, 16),
    ] {
        let text = format!("{name} is over, {result}");
        assert_whole_twice(ended(name, high, 125), &text, dots);
    }
}

#[test]
fn a_result_without_a_gain_is_whole_with_the_longest_name_also_on_the_second_try() {
    let name = "🎄".repeat(40);
    let text = format!("{name} is over. Nobody who signed up gained Coleweight.");
    assert_whole_twice(ended(&name, |_| 0.0, 125), &text, 18);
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

// A guild with a running competition of this name, whose 13 members have high gains.
pub(super) fn running(name: &str) -> (Core, Instant) {
    let midnight = wall(0) - SINCE_MIDNIGHT;
    guild_of_13_named(longest_name, |members, kept| {
        kept.coleweight.gains = gains(members, midnight);
        kept.competitions = vec![Competition {
            name: name.into(),
            ..competition(members, midnight, 30)
        }];
    })
}

// Hypixel refuses the first try as a repeat, and the second one has an ending.
#[test]
fn a_running_competition_shows_its_end_with_any_name_also_on_the_second_try() {
    let (wide, widest) = ("冬".repeat(40), "🎄".repeat(40));
    for (name, players) in [
        ("Winter Rush", 5),
        (NAME, 4),
        (wide.as_str(), 2),
        (widest.as_str(), 1),
    ] {
        let (mut core, now) = running(name);
        let tries = tries_of(&mut core, line("Guild > WWWWWWWWWWWWW_13: !comp"), now);
        assert_eq!(tries.len(), 2, "{tries:?}");
        for line in tries {
            assert!(line.contains(", ends in 29d 1h"), "{line}");
            assert_eq!(line.matches('#').count(), players, "{line}");
        }
    }
}

type AnswerRow = (
    &'static str,
    fn(&mut Competition),
    fn(&str) -> String,
    usize,
);

// Each with the number of trees that it has room for on the second try.
const ANSWERS_WITH_A_CUT_NAME: &[AnswerRow] = &[
    (
        "!comp",
        |one| {
            one.first += DAY * 30;
            one.last += DAY * 30;
            one.stage = Stage::Planned;
            one.sign_up_until = Some(one.last);
        },
        |name| {
            format!(
                "{name} starts in 29d 1h. 13 members have signed up. Sign up with !comp join by \
                 the end of 2024-01-12 UTC."
            )
        },
        31,
    ),
    (
        "!comp",
        |one| one.sign_ups.clear(),
        |name| {
            format!(
                "Nobody has signed up for {name} yet. It ends in 29d 1h. Sign up with !comp join."
            )
        },
        38,
    ),
    (
        "!comp",
        |_| {},
        |name| {
            format!("Nobody who signed up for {name} has gained Coleweight yet. It ends in 29d 1h.")
        },
        39,
    ),
    (
        "!comp leave",
        |one| one.sign_up_until = Some(one.first - DAY),
        |name| {
            format!(
                "WWWWWWWWWWWWW_13 is no longer signed up for {name}, and can't sign up again, \
                 because sign-ups are closed."
            )
        },
        31,
    ),
];

#[test]
fn a_competition_name_is_cut_only_where_its_answer_has_no_room_for_it() {
    let widest = "🎄".repeat(40);
    for (command, change, answer, room) in ANSWERS_WITH_A_CUT_NAME {
        let cut = format!("{}…", "🎄".repeat(*room));
        for (name, shown) in [("Winter Rush", "Winter Rush"), (&widest, &cut)] {
            let midnight = wall(0) - SINCE_MIDNIGHT;
            let (mut core, now) = guild_of_13_named(longest_name, |members, kept| {
                let mut one = Competition {
                    name: name.into(),
                    ..competition(members, midnight, 30)
                };
                change(&mut one);
                kept.competitions = vec![one];
            });
            let asks = line(&format!("Guild > WWWWWWWWWWWWW_13: {command}"));
            let tries = tries_of(&mut core, asks, now);
            assert_eq!(tries[0], format!("gc {}", answer(shown)));
        }
    }
}

// Hypixel takes four groups of digits for an IP address, so such a line would get commas.
#[test]
fn a_name_of_digits_stays_apart_from_its_coleweight() {
    let name = |index: u32| (12_345 + index).to_string();
    let (mut core, now) = guild_of_13_named(name, |_, kept| {
        kept.coleweight.profiles.truncate(2);
        kept.coleweight.profiles[0].weight = 727.59;
    });
    assert_eq!(
        in_game(&mut core, "!cw top", now),
        "Top Coleweight, #1 12346 at 727.59, #2 12347 at 2"
    );
}
