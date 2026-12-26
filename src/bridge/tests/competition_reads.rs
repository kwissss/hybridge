use super::competition_standings::signed_up;
use super::competition_world::{Shows, World, november};
use super::*;

const NOTE: &str = "Hybridge couldn't read 1 member at the end, so their last good read counts.";

fn result(world: &World) -> Option<&str> {
    let mut lines = world.lines.iter().map(String::as_str);
    lines.find(|line| line.starts_with("Winter Rush is over."))
}

#[test]
fn a_member_without_a_read_at_the_start_starts_from_the_last_good_one_in_the_day_before() {
    for (name, shows) in [
        ("reads-start-failed", Shows::Nothing),
        ("reads-start-hidden", Shows::Hidden),
    ] {
        let mut world = signed_up(name, &["Bob"]);
        // The daily read at 22:13 shows 100 coleweight.
        world.go_to(november(15, 23, 0));
        world.shows.insert(BOB, shows);
        world.go_to(november(16, 12, 0));
        world.weigh(&[(BOB, 104.0)]);
        world.go_to(november(17, 0, 5));
        let line = world.in_game("Bob", "!comp");
        assert!(line.contains("is Bob with 4."), "{line}");
    }
}

#[test]
fn a_member_without_a_read_in_the_day_before_the_start_starts_from_the_first_one_after_it() {
    let mut world = signed_up("reads-start-late", &["Bob"]);
    // The last good read is the one of the 14th.
    world.shows.insert(BOB, Shows::Nothing);
    world.go_to(november(16, 12, 0));
    world.weigh(&[(BOB, 104.0)]);
    world.go_to(november(17, 12, 0));
    let line = world.in_game("Bob", "!comp");
    assert!(line.starts_with("Nobody who signed up"), "{line}");
    world.weigh(&[(BOB, 106.0)]);
    world.go_to(november(18, 0, 5));
    let line = world.in_game("Bob", "!comp");
    assert!(line.contains("is Bob with 2."), "{line}");
}

// Alex gains 30 between the daily read of the 15th at 22:13 and midnight, and 1 on the 16th.
#[test]
fn a_competition_planned_in_the_first_hour_of_its_first_day_counts_from_the_read_before_midnight() {
    for (name, minute) in [("reads-plan-5", 5), ("reads-plan-55", 55)] {
        let mut world = World::new(name);
        world.go_to(november(15, 23, 0));
        world.weigh(&[(ALEX, 130.0)]);
        world.go_to(november(16, 0, minute));
        assert_eq!(world.plan("Winter Rush", "2023-11-16", "2023-11-16"), None);
        world.in_game("Alex", "!comp join");
        world.go_to(november(16, 12, 0));
        world.weigh(&[(ALEX, 131.0)]);
        world.go_to(november(17, 0, 5));
        let winner = "Winter Rush is over. The winner is Alex with 31.";
        assert_eq!(result(&world), Some(winner), "{minute}");
    }
}

// The same with a competition planned on the 14th for later, whose first day moves to today.
#[test]
fn a_competition_moved_to_today_counts_like_one_planned_at_that_time() {
    for (name, minute) in [("reads-move-5", 5), ("reads-move-55", 55)] {
        let mut world = World::new(name);
        assert_eq!(world.plan("Winter Rush", "2023-11-18", "2023-11-18"), None);
        world.go_to(november(15, 23, 0));
        world.weigh(&[(ALEX, 130.0)]);
        world.go_to(november(16, 0, minute));
        let moves = format!("competitions:changed:{}", world.stored()[0].id);
        let today = ["Winter Rush", "2023-11-16", "2023-11-16", ""];
        let moved = world.on_page("competitions", &moves, &today);
        assert_eq!(super::competition_world::refusal(&moved), None);
        world.in_game("Alex", "!comp join");
        world.start_again();
        world.go_to(november(16, 12, 0));
        world.weigh(&[(ALEX, 131.0)]);
        world.go_to(november(17, 0, 5));
        let winner = "Winter Rush is over. The winner is Alex with 31.";
        assert_eq!(result(&world), Some(winner), "{minute}");
    }
}

#[test]
fn a_bridge_that_comes_back_in_the_first_hour_counts_from_the_read_before_the_start() {
    let mut world = signed_up("reads-back-first-hour", &["Alex"]);
    world.go_to(november(15, 23, 0));
    world.weigh(&[(ALEX, 130.0)]);
    world.down_until(november(16, 0, 50));
    world.go_to(november(16, 12, 0));
    let line = world.in_game("Alex", "!comp");
    assert!(line.contains("is Alex with 30."), "{line}");
}

// Another competition ends at midnight, so every member is read then, as the day before.
#[test]
fn a_read_right_after_midnight_starts_also_a_competition_planned_later_that_day() {
    let mut world = World::new("reads-plan-later");
    world.plan("Spring Dig", "2023-11-15", "2023-11-15");
    world.go_to(november(15, 12, 0));
    world.weigh(&[(ALEX, 150.0)]);
    world.go_to(november(16, 0, 30));
    assert_eq!(world.plan("Winter Rush", "2023-11-16", "2023-11-18"), None);
    world.in_game("Alex", "!comp join");
    world.weigh(&[(ALEX, 152.0)]);
    world.go_to(november(17, 0, 5));
    let line = world.in_game("Alex", "!comp");
    assert!(line.contains("is Alex with 2."), "{line}");
}

#[test]
fn a_failed_read_at_the_end_is_tried_again_and_the_result_waits_for_it() {
    let mut world = signed_up("reads-end-again", &["Alex", "Bob"]);
    world.go_to(november(18, 23, 59));
    world.weigh(&[(ALEX, 101.0)]);
    world.shows.insert(BOB, Shows::Nothing);
    // Nobody waits for a member who did not sign up.
    world.shows.insert(CARL, Shows::Nothing);
    world.go_to(november(19, 0, 5));
    assert_eq!(result(&world), None);
    let waits = "Winter Rush is over. The result comes within an hour.";
    assert_eq!(world.in_game("Bob", "!comp"), waits);
    assert_eq!(
        world.on_discord(""),
        "## 🏆 Winter Rush\nIt is over. The result comes within an hour."
    );
    world.forget();
    world.go_to(november(19, 0, 9));
    assert_eq!(world.read, []);
    world.go_to(november(19, 0, 15));
    assert_eq!(world.read, [BOB]);
    world.weigh(&[(BOB, 102.0)]);
    world.go_to(november(19, 0, 25));
    assert_eq!(world.read, [BOB, BOB]);
    assert_eq!(
        result(&world),
        Some("Winter Rush is over. The first 2 are Bob with 2 and Alex with 1.")
    );
}

#[test]
fn after_an_hour_without_a_good_read_the_last_one_counts_and_the_result_says_so() {
    for (name, shows) in [
        ("reads-end-failed", Shows::Nothing),
        ("reads-end-hidden", Shows::Hidden),
    ] {
        let mut world = signed_up(name, &["Alex", "Bob"]);
        world.go_to(november(16, 0, 5));
        world.weigh(&[(ALEX, 101.0), (BOB, 103.0)]);
        world.go_to(november(18, 12, 0));
        world.shows.insert(BOB, shows);
        world.go_to(november(19, 0, 59));
        assert_eq!(result(&world), None);
        world.go_to(november(19, 1, 0));
        let line = "Winter Rush is over. The first 2 are Bob with 3 and Alex with 1. ";
        assert_eq!(result(&world), Some(&*format!("{line}{NOTE}")));
        let card = world.posts.last().unwrap();
        assert_eq!(
            card.sections.last().unwrap(),
            &format!(
                "-# 2023-11-16 to 2023-11-18 UTC. 2 members took part and gained 4 together.\n-# {NOTE}"
            )
        );
    }
}

#[test]
fn a_bridge_that_comes_back_late_uses_the_reads_from_before_the_end() {
    let mut world = signed_up("reads-down", &["Alex", "Bob"]);
    world.go_to(november(16, 0, 5));
    world.weigh(&[(ALEX, 101.0)]);
    world.go_to(november(18, 12, 0));
    world.weigh(&[(ALEX, 150.0), (BOB, 150.0)]);
    world.forget();
    world.down_until(november(19, 1, 1));
    world.go_to(november(19, 2, 0));
    assert_eq!(
        result(&world),
        Some(
            "Winter Rush is over. The winner is Alex with 1. Hybridge couldn't read 2 members at \
             the end, so their last good reads count."
        )
    );
    // The daily read comes after the result.
    assert_eq!(world.read.len(), 4);
}

#[test]
fn a_bridge_that_comes_back_within_the_hour_reads_the_members() {
    let mut world = signed_up("reads-down-short", &["Alex", "Bob"]);
    world.go_to(november(18, 12, 0));
    world.weigh(&[(ALEX, 150.0), (BOB, 151.0)]);
    world.down_until(november(19, 0, 50));
    world.go_to(november(19, 2, 0));
    assert_eq!(
        result(&world),
        Some("Winter Rush is over. The first 2 are Bob with 51 and Alex with 50.")
    );
}

#[test]
fn a_new_cost_table_after_the_end_gives_everyone_a_new_starting_value() {
    let mut world = signed_up("reads-end-costs", &["Alex", "Bob"]);
    world.go_to(november(18, 23, 59));
    world.weigh(&[(ALEX, 101.0)]);
    world.shows.insert(BOB, Shows::Nothing);
    world.go_to(november(19, 0, 5));
    world.costs = &super::coleweight_gains::OTHER_COSTS;
    world.weigh(&[(ALEX, 700.0), (BOB, 800.0)]);
    world.forget();
    world.go_to(november(19, 0, 15));
    world.read.sort();
    assert_eq!(world.read, [STEVE, ALEX, BOB, CARL]);
    assert_eq!(
        result(&world),
        Some("Winter Rush is over. The winner is Alex with 1.")
    );
}

#[test]
fn a_bridge_that_was_down_for_the_whole_competition_only_gives_the_result() {
    let mut world = signed_up("reads-down-whole", &["Alex"]);
    world.down_until(november(20, 0, 0));
    world.wait(60);
    assert_eq!(world.lines.len(), 1);
    assert!(result(&world).is_some());
    assert_eq!(world.posts.len(), 1);
    assert_eq!(world.posts[0].buttons, []);
}

// The daily read of the 15th at 22:13 shows 100 coleweight, and Alex gains 30 before midnight.
#[test]
fn the_first_try_after_a_failed_round_at_midnight_is_the_read_at_the_start() {
    // The second try comes too late for the read at the start.
    for (name, minute, gained) in [("reads-try-1", 5, "1"), ("reads-try-2", 15, "31")] {
        let mut world = signed_up(name, &["Alex"]);
        world.go_to(november(15, 23, 0));
        world.weigh(&[(ALEX, 130.0)]);
        world.costs = "[]";
        world.go_to(november(16, 0, minute));
        world.costs = super::coleweight_rounds::COSTS;
        world.go_to(november(16, 12, 0));
        world.weigh(&[(ALEX, 131.0)]);
        world.go_to(november(17, 0, 30));
        let line = world.in_game("Alex", "!comp");
        let expected = format!("is Alex with {gained}.");
        assert!(line.contains(&expected), "{minute}: {line}");
    }
}

// Spring Dig ends when Winter Rush starts, and the read of Alex at that midnight fails.
#[test]
fn a_gain_before_midnight_counts_in_only_one_of_two_competitions_in_a_row() {
    let mut world = World::new("reads-back-to-back");
    world.plan("Spring Dig", "2023-11-15", "2023-11-15");
    world.plan("Winter Rush", "2023-11-16", "2023-11-16");
    world.in_game("Alex", "!comp join");
    world.go_to(november(15, 12, 0));
    world.weigh(&[(ALEX, 150.0)]);
    world.go_to(november(15, 23, 50));
    world.shows.insert(ALEX, Shows::Nothing);
    world.go_to(november(16, 0, 4));
    world.weigh(&[(ALEX, 150.0)]);
    world.go_to(november(16, 0, 30));
    let winner = "Spring Dig is over. The winner is Alex with 50.";
    assert!(world.lines.iter().any(|line| line == winner));
    world.in_game("Alex", "!comp join");
    let line = world.in_game("Alex", "!comp");
    assert!(line.starts_with("Nobody who signed up"), "{line}");
    world.weigh(&[(ALEX, 152.0)]);
    world.go_to(november(17, 0, 5));
    assert_eq!(
        result(&world),
        Some("Winter Rush is over. The winner is Alex with 2.")
    );
}
