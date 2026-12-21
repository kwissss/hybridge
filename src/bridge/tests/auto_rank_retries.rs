use super::auto_rank_runs::{logged_in, on, read};
use super::auto_ranks::{guild, profile, ranked_list, rule};
use super::lookups::{deferred, edited, failed as lookup_failed, level_slash};
use super::members_page::{BRIDGE_ACCOUNT, feed, fetches};
use super::*;

// Nobody waits for a level, so a short failure of Hypixel gets more tries.
#[test]
fn one_failed_level_read_after_a_restart_is_tried_again_and_the_run_completes() {
    let rules = vec![
        rule("Member", None, None, None),
        rule("Elite", None, None, Some(200)),
    ];
    let (mut core, now, started) = logged_in(on(rules));
    let (later, _) = read(&mut core, started, now);
    core.handle(
        fetched(Fetch::Profiles(ALEX), &profile(ALEX, 23_456)),
        later,
    );
    let failed = core.handle(
        fetched_with_limit(Fetch::Profiles(BOB), 502, "", None),
        later,
    );
    assert_eq!(sends_over_time(&mut core, failed, later), []);
    let retry = later + Duration::from_secs(30);
    assert_eq!(core.handle(Event::Tick, retry - Duration::from_secs(1)), []);
    assert_eq!(
        core.handle(Event::Tick, retry),
        [Action::Fetch(Fetch::Profiles(BOB))]
    );
    let answered = core.handle(fetched(Fetch::Profiles(BOB), &profile(BOB, 1_000)), retry);
    assert_eq!(
        sends_over_time(&mut core, answered, retry),
        [Action::SendInGame("g setrank Alex Elite".into())]
    );
}

// A lookup that somebody waits for takes over the waiting try, and fails at once.
#[test]
fn a_lookup_of_a_level_that_waits_for_its_next_try_goes_out_at_once() {
    let rules = vec![
        rule("Member", None, None, None),
        rule("Elite", None, None, Some(200)),
    ];
    let (mut core, now, started) = logged_in(on(rules));
    let (later, _) = read(&mut core, started, now);
    core.handle(
        fetched_with_limit(Fetch::Profiles(BOB), 502, "", None),
        later,
    );
    let asked = core.handle(level_slash("Bob", "t1"), later);
    assert_eq!(asked, [deferred("t1"), Action::Fetch(Fetch::Profiles(BOB))]);
    let failed = core.handle(
        fetched_with_limit(Fetch::Profiles(BOB), 502, "", None),
        later,
    );
    assert!(
        failed.contains(&edited(
            "t1",
            lookup_failed("The Hypixel API is not available. Try again later.")
        )),
        "{failed:?}"
    );
}

#[test]
fn a_failed_guild_read_of_the_run_is_tried_again() {
    let rules = vec![
        rule("Member", None, None, None),
        rule("Elite", Some(50_000), None, None),
    ];
    let (mut core, now, started) = logged_in(on(rules));
    assert!(fetches(&started).contains(&&Fetch::Guild(BRIDGE_ACCOUNT)));
    let mut actions = started;
    actions.extend(core.handle(
        fetched_with_limit(Fetch::Guild(BRIDGE_ACCOUNT), 503, "", None),
        now,
    ));
    sends_over_time(&mut core, actions, now);
    let listed = feed(&mut core, ranked_list(), now + Duration::from_secs(6));
    assert_eq!(
        sends_over_time(&mut core, listed, now + Duration::from_secs(6)),
        []
    );
    let retry = now + Duration::from_secs(30);
    let retried = core.handle(Event::Tick, retry);
    assert_eq!(fetches(&retried), [&Fetch::Guild(BRIDGE_ACCOUNT)]);
    let answered = core.handle(fetched(Fetch::Guild(BRIDGE_ACCOUNT), &guild()), retry);
    assert_eq!(
        sends_over_time(&mut core, answered, retry),
        [Action::SendInGame("g setrank Alex Elite".into())]
    );
}

fn skips(actions: &[Action]) -> usize {
    (actions.iter())
        .filter(|action| {
            matches!(action, Action::Alert { kind, .. } if *kind == AlertKind::AutoRanksSkipped)
        })
        .count()
}

// Bob's profile read fails on the first try and on each try after it.
fn bob_fails(core: &mut Core, from: Instant) -> (Instant, Vec<Action>) {
    let mut at = from;
    let mut actions = vec![];
    for wait in [0, 30, 120, 300] {
        at += Duration::from_secs(wait);
        actions.extend(core.handle(Event::Tick, at));
        actions.extend(core.handle(fetched_with_limit(Fetch::Profiles(BOB), 500, "", None), at));
    }
    (at, actions)
}

#[test]
fn a_run_that_misses_data_runs_again_after_an_hour_with_one_alert() {
    let rules = vec![
        rule("Member", None, None, None),
        rule("Elite", None, None, Some(200)),
    ];
    let (mut core, now, started) = logged_in(on(rules));
    assert!(
        started.contains(&Action::Save(Part::LastRankRun(Some(wall(2))))),
        "{started:?}"
    );
    let (later, _) = read(&mut core, started, now);
    core.handle(
        fetched(Fetch::Profiles(ALEX), &profile(ALEX, 23_456)),
        later,
    );
    let (_, failed) = bob_fails(&mut core, later);
    assert_eq!(skips(&failed), 1, "{failed:?}");
    // A restart keeps the time, so the next run comes an hour after this one.
    let next = wall(2) + Duration::from_secs(3600);
    assert!(
        failed.contains(&Action::Save(Part::LastRankRun(Some(
            next - Duration::from_secs(86_400)
        )))),
        "{failed:?}"
    );
    let again = now + Duration::from_secs(3600);
    let early = core.handle(Event::Tick, again - Duration::from_secs(60));
    assert_eq!(fetches(&early), Vec::<&Fetch>::new());
    let mut actions = core.handle(Event::Tick, again);
    assert_eq!(fetches(&actions), [&Fetch::Guild(BRIDGE_ACCOUNT)]);
    actions.extend(core.handle(fetched(Fetch::Guild(BRIDGE_ACCOUNT), &guild()), again));
    sends_over_time(&mut core, actions, again);
    let listed = feed(&mut core, ranked_list(), again + Duration::from_secs(6));
    assert_eq!(fetches(&listed), [&Fetch::Profiles(BOB)]);
    let mut actions = sends_over_time(&mut core, listed, again + Duration::from_secs(6));
    let (_, failed) = bob_fails(&mut core, again + Duration::from_secs(12));
    actions.extend(failed);
    assert_eq!(skips(&actions), 0, "{actions:?}");
}
