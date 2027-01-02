// The ways in which a daily run ends, also with a restart, and when the next one starts. The run
// that misses a UUID is in daily_run_requests.rs.
use super::auto_rank_runs::{logged_in, on, only_alex_has_the_days, read};
use super::auto_ranks::rule;
use super::coleweight::{at_place, coleweight};
use super::coleweight_ranks::promotions;
use super::daily_run_requests::run_times;
use super::members_page::four_members;
use super::other_guild::{World, confirmed, moved};
use super::panel::{member_press, panel_press};
use super::rank_graces::DAY;
use super::roles::synced_settings;
use super::*;

const SECOND: Duration = Duration::from_secs(1);

fn elite(days: Option<u32>) -> Vec<RankRule> {
    vec![
        rule("Member", None, None, None),
        rule("Elite", None, days, None),
    ]
}

#[test]
fn a_run_with_a_rank_without_a_condition_ends_and_the_next_one_starts_a_day_later() {
    let (mut core, now, started) = logged_in(on(elite(None)));
    // The run started with the member list, before the guild info.
    let start = now - 2 * SECOND;
    assert_eq!(run_times(&started), [None]);
    let (_, listed) = read(&mut core, started, now);
    assert_eq!(run_times(&listed), [Some(wall(2))]);
    let early = core.handle(Event::Tick, start + DAY - SECOND);
    assert_eq!(run_times(&early), []);
    let next = core.handle(Event::Tick, start + DAY);
    assert_eq!(run_times(&next), [None]);
}

#[test]
fn a_run_ends_with_the_switch_and_the_next_one_starts_a_day_after_its_start() {
    for switched_off in [false, true] {
        let (mut core, now, mut started) = logged_in(only_alex_has_the_days(elite(Some(200))));
        let start = now - 2 * SECOND;
        let open = member_press("open:auto_ranks", &[], &[ADMIN_ROLE], false, "t1");
        started.extend(core.handle(open, now));
        let toggle = |token| panel_press("toggle:auto_ranks.enabled", &[], token);
        if switched_off {
            let ended = core.handle(toggle("b1"), now);
            assert_eq!(run_times(&ended), [Some(wall(2))]);
        }
        let (later, listed) = read(&mut core, started, now);
        let sent = sends_over_time(&mut core, listed, later);
        if !switched_off {
            assert_eq!(promotions(&sent), ["Alex Elite"]);
            continue;
        }
        assert_eq!(promotions(&sent), Vec::<String>::new());
        let on_again = core.handle(toggle("b2"), later);
        let sent = sends_over_time(&mut core, on_again, later);
        assert_eq!(promotions(&sent), Vec::<String>::new());
        let early = core.handle(Event::Tick, start + DAY - SECOND);
        assert_eq!(run_times(&early), []);
        let next = core.handle(Event::Tick, start + DAY);
        assert_eq!(run_times(&next), [None]);
    }
}

// A run that waits for the places of its members.
fn reading_places(name: &str) -> World {
    let settings = (synced_settings().0)
        .with_auto_ranks(true)
        .with_coleweight(true);
    let rules = vec![
        rule("Member", None, None, None),
        RankRule {
            global_place: Some(5_000),
            ..rule("Officer", None, None, None)
        },
    ];
    let mut world = World::keeping(settings, vec![Part::RankRules(rules)], name);
    let waits = world.wait(60);
    assert_eq!(run_times(&waits), []);
    world
}

#[test]
fn a_run_ends_when_the_account_is_in_another_guild_and_a_new_one_starts_after_the_answer() {
    let mut world = reading_places("rank-run-other-guild");
    let gone = moved(&mut world);
    assert_eq!(run_times(&gone), []);
    assert_eq!(run_times(&world.wait(60)), []);
    let confirmed = confirmed(&mut world);
    assert_eq!(run_times(&confirmed), [None]);
    let ended = places_read(&mut world, &[STEVE, ALEX, BOB, CARL, DAVE], 60);
    // The clock of the world starts at wall(2). The list that counts is answered after 141 seconds of
    // ticks, and the run starts with it.
    assert_eq!(run_times(&ended), [Some(wall(143))]);
}

// ninjune.dev answers each read of these members with the place 100.
fn places_read(world: &mut World, members: &[PlayerUuid], seconds: u64) -> Vec<Action> {
    let mut actions = Vec::new();
    for _ in 0..seconds {
        for member in members {
            let place = fetched(coleweight(*member), &at_place(100));
            actions.extend(world.handle(place));
        }
        actions.extend(world.wait(1));
    }
    actions
}

// The run starts, and the bridge restarts or not before ninjune.dev answers the first read. Gives
// the promotions of the 10 minutes after that, and the full hours from then until the next run
// starts.
fn promoted_after(restart: bool) -> (Vec<String>, Option<u64>) {
    let mut world = reading_places(&format!("rank-run-restart-{restart}"));
    let mut actions = Vec::new();
    if restart {
        world = world.restart();
        actions.extend(world.list(four_members()));
    }
    actions.extend(places_read(&mut world, &[STEVE, ALEX, BOB, CARL], 600));
    let hours = (0..48).find(|_| {
        world.now += 3_600 * SECOND;
        !run_times(&world.wait(1)).is_empty()
    });
    (promotions(&actions), hours)
}

#[test]
fn a_run_that_a_restart_stops_during_its_reads_starts_again() {
    let promoted = || vec!["Alex Officer".to_string(), "Bob Officer".to_string()];
    assert_eq!(promoted_after(false), (promoted(), Some(23)), "control");
    assert_eq!(promoted_after(true), (promoted(), Some(23)));
}

#[test]
fn a_restart_after_a_run_that_is_done_starts_no_second_run_on_that_day() {
    let mut world = reading_places("rank-run-restart-done");
    let ended = places_read(&mut world, &[STEVE, ALEX, BOB, CARL], 600);
    assert_eq!(promotions(&ended), ["Alex Officer", "Bob Officer"]);
    world = world.restart();
    let mut actions = world.list(four_members());
    for _ in 0..23 {
        world.now += 3_600 * SECOND;
        actions.extend(world.wait(1));
    }
    assert_eq!(run_times(&actions), []);
    // The clock of the world is back at its start after the restart.
    world.now += 3_600 * SECOND;
    assert_eq!(run_times(&world.wait(1)), [None]);
}

// A stop fails the read of the member list, and a crash tells the bridge nothing.
#[test]
fn a_run_after_new_rules_starts_again_after_a_restart_before_its_member_list() {
    for stop in [None, Some(Event::ShuttingDown(StopReason::Sigterm))] {
        let case = format!("{stop:?}");
        assert_eq!(
            promoted_after_new_rules(stop),
            ["Alex Officer", "Bob Officer"],
            "{case}"
        );
    }
}

// The last run was an hour before the start, and the new rules start one early.
fn promoted_after_new_rules(stop: Option<Event>) -> Vec<String> {
    let settings = (synced_settings().0).with_auto_ranks(true);
    let rules = vec![
        rule("Member", None, None, None),
        rule("Officer", None, Some(5_000), None),
    ];
    let last_run = Part::LastRankRun(Some(wall(2) - 3_600 * SECOND));
    let parts = vec![Part::RankRules(rules), last_run];
    let mut world = World::keeping(settings, parts, "rank-run-restart-rules");
    let open = member_press("open:auto_ranks", &[], &[ADMIN_ROLE], false, "t1");
    let mut before = world.handle(open);
    before.extend(world.list(four_members()));
    assert_eq!(run_times(&before), []);
    for press in [
        panel_press("auto_ranks:conditions:Officer", &["off", "1", "off"], "b1"),
        panel_press("auto_ranks:save", &[], "b2"),
    ] {
        world.handle(press);
    }
    let confirmed = world.handle(panel_press("auto_ranks:confirm", &[], "b3"));
    assert_eq!(run_times(&confirmed), [None]);
    let at_stop: Vec<Action> = (stop.into_iter())
        .flat_map(|stop| world.handle(stop))
        .collect();
    assert_eq!(run_times(&at_stop), []);
    assert_eq!(promotions(&at_stop), Vec::<String>::new());
    let mut world = world.restart();
    // The first list is the one of the login, and the second one that of the run.
    let mut after = world.list(four_members());
    after.extend(world.list(four_members()));
    promotions(&after)
}
