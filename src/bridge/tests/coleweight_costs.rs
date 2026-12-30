use std::sync::LazyLock;

use super::coleweight::asked;
use super::coleweight_gains::{Days, NO_GAINS};
use super::coleweight_rounds::{COSTS, costs, weights};
use super::*;

// The recorded table with another cost of the experience.
pub(super) static OTHER_COSTS: LazyLock<String> =
    LazyLock::new(|| COSTS.replacen("2400000", "2500000", 1));

fn failed_costs() -> [Event; 4] {
    let fails = |status, body: &str| super::lookups::answered(Fetch::ColeweightCosts, status, body);
    // The service sends its own errors with status 200.
    [
        fails(502, COSTS),
        fails(200, r#"{"code":102}"#),
        fails(200, "[]"),
        fails(200, r#"[{"cost":"none"}]"#),
    ]
}

#[test]
fn a_cost_table_that_changed_between_two_rounds_sets_new_starting_values() {
    let mut days = Days::new();
    let table = || [costs(&OTHER_COSTS), costs(&OTHER_COSTS)];
    days.round(0, weights(&[(ALEX, 100.0), (BOB, 50.0)]));
    days.round(1, weights(&[(ALEX, 105.0), (BOB, 50.0)]));
    days.round_with(2, table(), weights(&[(ALEX, 80.0)]));
    // The earlier gains stay, and the board shows only weights of the new table.
    assert_eq!(
        days.asks("!cw week"),
        "Top coleweight (7d), #1 Alex +5 (2d)"
    );
    assert_eq!(days.asks("!cw top"), "Top coleweight, #1 Alex 80");
    days.round_with(3, table(), weights(&[(ALEX, 81.0), (BOB, 90.0)]));
    assert_eq!(
        days.asks("!cw week"),
        "Top coleweight (7d), #1 Alex +6 (3d)"
    );
}

#[test]
fn a_round_whose_cost_table_changed_counts_nothing_and_the_next_one_starts_again() {
    let mut days = Days::new();
    days.round(0, weights(&[(ALEX, 100.0)]));
    days.round(1, weights(&[(ALEX, 105.0)]));
    let change = [costs(COSTS), costs(&OTHER_COSTS)];
    days.round_with(2, change, weights(&[(ALEX, 200.0)]));
    assert_eq!(
        days.asks("!cw week"),
        "Top coleweight (7d), #1 Alex +5 (1d)"
    );
    // Even when the table is the one of the first rounds again.
    days.round(3, weights(&[(ALEX, 300.0)]));
    assert_eq!(
        days.asks("!cw week"),
        "Top coleweight (7d), #1 Alex +5 (3d)"
    );
    days.round(4, weights(&[(ALEX, 301.0)]));
    assert_eq!(
        days.asks("!cw week"),
        "Top coleweight (7d), #1 Alex +6 (4d)"
    );
}

#[test]
fn a_round_without_its_second_cost_table_counts_nothing_and_the_next_one_catches_up() {
    for failed in failed_costs() {
        let mut days = Days::new();
        days.round(0, weights(&[(ALEX, 100.0)]));
        days.round_with(1, [costs(COSTS), failed], weights(&[(ALEX, 110.0)]));
        assert_eq!(days.asks("!cw week"), NO_GAINS);
        days.round(2, weights(&[(ALEX, 120.0)]));
        assert_eq!(
            days.asks("!cw week"),
            "Top coleweight (7d), #1 Alex +20 (2d)"
        );
    }
}

#[test]
fn a_round_without_its_first_cost_table_reads_nobody_and_tries_again_in_an_hour() {
    for failed in failed_costs() {
        let mut days = Days::new();
        days.waiting.clear();
        assert_eq!(asked(&days.core.handle(failed, days.at)), []);
        let hour = days.start + Duration::from_secs(3_600);
        let early = days.core.handle(Event::Tick, hour - Duration::from_secs(1));
        assert_eq!(asked(&early), []);
        days.waiting = days.core.handle(Event::Tick, hour);
        days.at = hour;
        days.round(0, weights(&[(ALEX, 100.0)]));
        assert_eq!(days.asks("!cw top"), "Top coleweight, #1 Alex 100");
    }
}
