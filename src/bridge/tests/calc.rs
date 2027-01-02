// !calc works out a sum. It answers with the sum as it read it and with the result.
use proptest::prelude::*;
use proptest::test_runner::FileFailurePersistence;

use super::fun::steve_types;
use super::help_cards::card_for;
use super::help_words::answer_in_game;
use super::live_answers::{from_both, told};
use super::repeat_endings::tries_of;
use super::*;

const HINT: &str = "Type a sum, for example !calc 64 * 2.5m.";
const TOO_LARGE: &str = "That number is too large for !calc.";

fn answers(rows: &[(&str, &str)]) {
    for (typed, expected) in rows {
        let line = answer_in_game(settings(), &format!("!calc {typed}"));
        assert_eq!(line, *expected, "{typed}");
    }
}

#[test]
fn calc_works_out_each_sign_in_its_order() {
    answers(&[
        ("64 * 2.5m", "64 * 2.5m = 160,000,000"),
        ("2 + 3", "2 + 3 = 5"),
        ("2 - 3", "2 - 3 = -1"),
        ("7 / 2", "7 / 2 = 3.5"),
        ("2 + 3 * 4", "2 + 3 * 4 = 14"),
        ("2 * 3 + 4", "2 * 3 + 4 = 10"),
        ("20 - 6 / 2", "20 - 6 / 2 = 17"),
        ("10 - 4 - 3", "10 - 4 - 3 = 3"),
        ("24 / 4 / 2", "24 / 4 / 2 = 3"),
        ("24 / 4 * 2", "24 / 4 * 2 = 12"),
        ("2.5m", "2.5m = 2,500,000"),
    ]);
}

#[test]
fn calc_works_out_brackets_first() {
    answers(&[
        ("(2 + 3) * 4", "(2 + 3) * 4 = 20"),
        ("2*(3+(4-1))", "2 * (3 + (4 - 1)) = 12"),
        ("( 2 + 3 )", "(2 + 3) = 5"),
        ("4 * ( 2 + 3 )", "4 * (2 + 3) = 20"),
        ("( ( 2 + 3 ) )", "((2 + 3)) = 5"),
        ("( 2 + 3 ) ....", "(2 + 3) = 5"),
    ]);
}

#[test]
fn calc_takes_a_minus_in_front_of_a_number_or_a_bracket() {
    answers(&[
        ("-5 + 3", "-5 + 3 = -2"),
        ("- 5 * 2", "-5 * 2 = -10"),
        ("3 * -5", "3 * -5 = -15"),
        ("3 - -5 - 1", "3 - -5 - 1 = 7"),
        ("10 / -5 * 2", "10 / -5 * 2 = -4"),
        ("-(2 + 3) * 2", "-(2 + 3) * 2 = -10"),
        ("10 - -(2 - -3)", "10 - -(2 - -3) = 15"),
        ("0 * -5", "0 * -5 = 0"),
    ]);
}

#[test]
fn calc_takes_x_endings_commas_and_any_spaces() {
    answers(&[
        ("64x2.5m", "64 * 2.5m = 160,000,000"),
        ("64 X 2", "64 * 2 = 128"),
        ("(1 + 1)x3", "(1 + 1) * 3 = 6"),
        ("2k + 3m + 1b", "2k + 3m + 1b = 1,003,002,000"),
        ("2K + 3M + 1B", "2k + 3m + 1b = 1,003,002,000"),
        ("0.5k", "0.5k = 500"),
        ("1.2t", "1.2t = 1,200,000,000,000"),
        ("2T + 1b", "2t + 1b = 2,001,000,000,000"),
        ("1,000 * 5", "1,000 * 5 = 5,000"),
        ("1,234,567.5 * 2", "1,234,567.5 * 2 = 2,469,135"),
        ("1,000k", "1,000k = 1,000,000"),
        ("  2+3  *   4 ", "2 + 3 * 4 = 14"),
    ]);
}

#[test]
fn calc_ignores_the_signs_after_a_sum() {
    answers(&[
        ("2 + 3 ....", "2 + 3 = 5"),
        ("2 + 3....", "2 + 3 = 5"),
        ("2 + 3 !!! ,,,", "2 + 3 = 5"),
        ("2 + 3,,,,", "2 + 3 = 5"),
        ("2 + 3 ---", "2 + 3 = 5"),
        ("2 + 3 :)", "2 + 3 = 5"),
    ]);
}

#[test]
fn calc_rounds_the_result_to_two_decimals() {
    answers(&[
        ("10 / 4", "10 / 4 = 2.5"),
        ("10 / 3", "10 / 3 = 3.33"),
        ("20 / 3", "20 / 3 = 6.67"),
        ("1 / 3 * 3", "1 / 3 * 3 = 1"),
        ("1.005 * 1", "1.005 * 1 = 1.01"),
        ("-1.005 * 1", "-1.005 * 1 = -1.01"),
        ("0.05 + 0.02", "0.05 + 0.02 = 0.07"),
        ("5.999 + 0", "5.999 + 0 = 6"),
        ("0 - 0.001", "0 - 0.001 = 0"),
        ("-7 / 2", "-7 / 2 = -3.5"),
        // An `f64` of this size moves in steps of 0.125.
        (
            "987,654,321,987,654.25 + 0.06",
            "987,654,321,987,654.25 + 0.06 = 987,654,321,987,654.31",
        ),
    ]);
}

#[test]
fn calc_without_a_sum_that_makes_sense_shows_an_example() {
    assert_eq!(answer_in_game(settings(), "!calc"), HINT);
    for typed in [
        "....",
        "hello",
        "* 2 + 3",
        "+5",
        "--5",
        "2 + * 3",
        "2 3",
        "2(3)",
        "2 ^ 3",
        "2kk",
        "2.5 m",
        "2tt",
        "1 + 2 apples",
        "1.2.3",
        "1,5 + 2",
        "1,0000",
        "1000,000",
        "(2 + 3",
        "((2 + 3)",
        "(2 + 3 ....",
        "(2 + 3 *) 2",
        "2 + 3)",
        "2 + 3 )",
        "()",
        "100 * 5%",
        "10 % 3",
        "5 / 0",
        "5 / (2 - 2)",
        "1b * 1b * 1b * 1b * 1b apples",
    ] {
        let line = answer_in_game(settings(), &format!("!calc {typed}"));
        assert_eq!(line, HINT, "{typed}");
    }
    let settings = settings().with_command_prefix("?".into());
    assert_eq!(
        answer_in_game(settings, "?calc"),
        "Type a sum, for example ?calc 64 * 2.5m."
    );
}

#[test]
fn calc_says_when_the_result_is_too_large() {
    answers(&[
        (
            "999999b + 999,999,999.99",
            "999999b + 999,999,999.99 = 999,999,999,999,999.99",
        ),
        ("999999b + 999,999,999.995", TOO_LARGE),
        ("1000000b", TOO_LARGE),
        ("999t", "999t = 999,000,000,000,000"),
        ("1000T", TOO_LARGE),
        ("-1000000b", TOO_LARGE),
        ("1000000b / 10", "1000000b / 10 = 100,000,000,000,000"),
        // A step on the way has 46 digits.
        ("1b * 1b * 1b * 1b * 1b / 1b / 1b / 1b / 1b", TOO_LARGE),
        (&"9".repeat(200), TOO_LARGE),
        (&format!("1 / 1{}", "0".repeat(200)), TOO_LARGE),
    ]);
    let settings = settings().with_command_prefix("?".into());
    assert_eq!(
        answer_in_game(settings, "?calc 1000000b"),
        "That number is too large for ?calc."
    );
}

// The whole lines have 198 and 222 characters. The game takes 252, and the ending of the second try
// adds about a fifth of the line.
#[test]
fn a_sum_that_is_too_long_for_one_line_gets_only_the_result() {
    let ones = |count: usize| vec!["1"; count].join(" + ");
    let whole = format!("{} = 49", ones(49));
    for (count, expected) in [(49, whole.as_str()), (55, "55")] {
        let (mut core, now) = settled_core_with(knows_steve());
        let asks = steve_types(&format!("!calc {}", ones(count)));
        let tries = tries_of(&mut core, asks, now);
        let [first, second] = tries.as_slice() else {
            panic!("{tries:?}");
        };
        assert_eq!(*first, format!("gc {expected}"));
        assert!(second.starts_with(first.as_str()), "{second}");
    }
    let (mut core, now) = settled_core_with(knows_steve());
    let actions = core.handle(steve_types(&format!("!calc {}", ones(55))), now);
    let (_, post) = told(shown_over_time(&mut core, actions, now));
    assert_eq!(post, "**55**");
}

#[test]
fn the_bridge_channel_shows_the_signs_as_typed_and_the_result_in_bold() {
    for (typed, line, post) in [
        (
            "!calc 2x3*64",
            "gc 2 * 3 * 64 = 384",
            "2 \\* 3 \\* 64 = **384**",
        ),
        ("!calc 5 - 9", "gc 5 - 9 = -4", "5 - 9 = **-4**"),
        (
            "!calc",
            "gc Type a sum, for example !calc 64 * 2.5m.",
            "Type a sum, for example !calc 64 \\* 2.5m.",
        ),
    ] {
        for asks in from_both(typed) {
            let (mut core, now) = settled_core_with(knows_steve());
            let actions = core.handle(asks, now);
            let shown = told(shown_over_time(&mut core, actions, now));
            assert_eq!(shown, (line.into(), post.into()), "{typed}");
        }
    }
}

#[test]
fn a_member_can_correct_a_sum_after_three_seconds() {
    let (mut core, now) = settled_core_with(knows_steve());
    let first = core.handle(steve_types("!calc 2 +* 3"), now);
    assert_eq!(echoed_parts(&mut core, first, now), [gc(HINT)]);
    let at = |ms| now + Duration::from_millis(ms);
    let asks = || steve_types("!calc 2 * 3");
    assert_eq!(sends(core.handle(asks(), at(2_900))), []);
    assert_eq!(sends(core.handle(asks(), at(3_000))), [gc("2 * 3 = 6")]);
}

#[test]
fn calc_works_while_the_fun_commands_are_off() {
    let off = || settings().with_fun_commands(false);
    for (typed, expected) in [
        ("!calc 2 + 3", "2 + 3 = 5"),
        ("!help fun", "Fun commands are !calc."),
        (
            "!help calc",
            "!calc <sum>. Work out a sum, such as 64 * 2.5m.",
        ),
    ] {
        assert_eq!(answer_in_game(off(), typed), expected, "{typed}");
    }
    assert_eq!(
        card_for(off(), "fun"),
        answer(
            "Fun",
            "`!calc <sum>` · Work out a sum, such as 64 * 2.5m\n\
             -# Commands with `!` work in the bridge channels.",
            GREEN,
        )
    );
}

// Each bracket adds a level, and Discord takes a message of up to 4,000 characters.
#[test]
fn calc_takes_as_many_brackets_as_a_message_holds() {
    let typed = format!("{}7{}", "-(".repeat(1_300), ")".repeat(1_300));
    answers(&[(&typed, "7"), (&"(".repeat(4_000), HINT)]);
}

fn typed_text() -> impl Strategy<Value = String> {
    let signs = vec![
        "+", "-", "*", "/", "x", "(", ")", ",", ".", "k", "m", "b", "t", " ", "0", ",000", "%", "_",
    ];
    let piece = prop_oneof![
        8 => "[0-9]{1,30}",
        8 => prop::sample::select(signs).prop_map(String::from),
        1 => "\\PC{0,5}",
    ];
    prop::collection::vec(piece, 0..30).prop_map(|pieces| pieces.concat())
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 256,
        ..ProptestConfig::with_failure_persistence(
            FileFailurePersistence::WithSource("proptest-regressions"),
        )
    })]

    #[test]
    fn any_text_after_calc_gets_an_answer(typed in typed_text()) {
        let line = answer_in_game(settings(), &format!("!calc {typed}"));
        prop_assert!(
            line == HINT || line == TOO_LARGE || line.ends_with(|end: char| end.is_ascii_digit()),
            "{line}"
        );
    }
}
