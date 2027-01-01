// The ways in which a daily run ends without a result, and when the next one starts. The run that is
// done and the one that misses a UUID are in auto_rank_runs.rs and daily_run_requests.rs.
use super::auto_rank_runs::{logged_in, on, only_alex_has_the_days, read};
use super::auto_ranks::rule;
use super::coleweight_ranks::promotions;
use super::daily_run_requests::run_times;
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
    assert_eq!(run_times(&started), [Some(wall(2))]);
    let (_, listed) = read(&mut core, started, now);
    assert_eq!(run_times(&listed), []);
    let early = core.handle(Event::Tick, start + DAY - SECOND);
    assert_eq!(run_times(&early), []);
    let next = core.handle(Event::Tick, start + DAY);
    assert_eq!(run_times(&next), [Some(wall(2) + DAY)]);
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
            core.handle(toggle("b1"), now);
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
        assert_eq!(run_times(&next), [Some(wall(2) + DAY)]);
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
    let before = world.core.wall_time(world.now);
    let confirmed = confirmed(&mut world);
    let after = world.core.wall_time(world.now);
    let [Some(start)] = run_times(&confirmed)[..] else {
        panic!("{confirmed:?}");
    };
    assert!((before..=after).contains(&start), "{start:?}");
}
