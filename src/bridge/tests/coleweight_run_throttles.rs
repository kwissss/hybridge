use super::auto_rank_runs::{logged_in, on, read};
use super::auto_ranks::rule;
use super::coleweight::{asked, throttled};
use super::coleweight_ranks::{
    DAY, HOUR, alerts, answer_reads, member_elite_officer, name_of, placed, places, promotions,
    running, unchecked, with_coleweight,
};
use super::*;

// ninjune.dev names the wait, and the rest of the run goes on after it.
#[test]
fn a_throttle_stops_the_reads_until_it_ends() {
    let (mut core, now, listed) = running(member_elite_officer());
    let [Fetch::Coleweight(first)] = asked(&listed)[..] else {
        panic!("{listed:?}");
    };
    let wait = Duration::from_secs(90);
    core.handle(throttled(first, Some(wait)), now);
    // Each tick sees the same throttle, which counts once.
    for second in 1..90 {
        let ticked = core.handle(Event::Tick, now + Duration::from_secs(second));
        assert_eq!(asked(&ticked), [], "{second}");
    }
    let after = core.handle(Event::Tick, now + wait);
    let (_, read, all) = answer_reads(&mut core, after, now + wait, places(&[]));
    assert_eq!(read.len(), 3);
    assert_eq!(alerts(&all), [&unchecked(name_of(first), 104)]);
}

// Ticks once a minute for this long.
fn ticks(core: &mut Core, from: Instant, length: Duration) -> Vec<Action> {
    (1..=length.as_secs() / 60)
        .flat_map(|minute| core.handle(Event::Tick, from + Duration::from_secs(60 * minute)))
        .collect()
}

// A run waits 5 minutes for ninjune.dev at most. The members read so far still move up.
#[test]
fn a_long_throttle_ends_the_reads_of_the_run_at_once() {
    let rules = vec![
        rule("Member", None, None, None),
        rule("Elite", None, Some(200), None),
        placed("Officer", 100),
    ];
    // The reads have no fixed order, so the bridge knows Alex's place from the start.
    let (settings, kept) = with_coleweight(on(rules));
    let coleweight = ColeweightHistory {
        places: vec![CheckedPlace {
            uuid: ALEX,
            at: wall(0),
            place: Some(17_745),
        }],
        ..ColeweightHistory::default()
    };
    let (mut core, now, started) = logged_in((settings, Kept { coleweight, ..kept }));
    let (now, listed) = read(&mut core, started, now);
    let throttle = HOUR * 6;
    let [Fetch::Coleweight(uuid)] = asked(&listed)[..] else {
        panic!("{listed:?}");
    };
    let mut all = core.handle(throttled(uuid, Some(throttle)), now);
    all.extend(ticks(&mut core, now, throttle));
    assert_eq!(asked(&all), []);
    assert_eq!(promotions(&all), ["Alex Elite"]);
    assert_eq!(alerts(&all), [&unchecked("Bob, Carl, Steve", 10)]);
    // The next daily run tries again.
    let start = now + DAY;
    let started = core.handle(Event::Tick, start);
    let (later, listed) = read(&mut core, started, start);
    let (_, players, _) = answer_reads(&mut core, listed, later, places(&[]));
    assert_eq!(players.len(), 4);
}

#[test]
fn the_alert_names_the_members_whom_a_long_throttle_left_unread() {
    let (mut core, now, listed) = running(member_elite_officer());
    let fails = |uuid| throttled(uuid, Some(Duration::from_secs(301)));
    let (_, players, all) = answer_reads(&mut core, listed, now, fails);
    assert_eq!(players.len(), 1);
    assert_eq!(alerts(&all), [&unchecked("Alex, Bob, Carl, Steve", 10)]);
}

// Each throttle is short, but the run would wait 7 minutes for the three of them.
#[test]
fn short_throttles_that_repeat_end_the_reads_of_the_run_too() {
    let (mut core, now, listed) = running(member_elite_officer());
    let wait = Duration::from_secs(140);
    let mut actions = listed;
    for count in 0..3 {
        let at = now + wait * count;
        let [Fetch::Coleweight(uuid)] = asked(&actions)[..] else {
            panic!("read {count}: {actions:?}");
        };
        assert_eq!(alerts(&actions), Vec::<&Action>::new(), "read {count}");
        let mut waited = core.handle(throttled(uuid, Some(wait)), at);
        waited.extend(core.handle(Event::Tick, at + wait - Duration::from_secs(1)));
        assert_eq!(asked(&waited), [], "read {count}");
        if count == 2 {
            assert_eq!(alerts(&waited), [&unchecked("Alex, Bob, Carl, Steve", 290)]);
        }
        actions = core.handle(Event::Tick, at + wait);
    }
    assert_eq!(asked(&actions), []);
}

// Only the time that a run waits counts, so a throttle late in a long run does not end it.
#[test]
fn a_short_throttle_late_in_a_run_does_not_end_its_reads() {
    let (mut core, now, listed) = running(member_elite_officer());
    let wait = Duration::from_secs(60);
    let [Fetch::Coleweight(first)] = asked(&listed)[..] else {
        panic!("{listed:?}");
    };
    core.handle(throttled(first, Some(wait)), now);
    let next = core.handle(Event::Tick, now + wait);
    let [Fetch::Coleweight(second)] = asked(&next)[..] else {
        panic!("{next:?}");
    };
    let late = now + Duration::from_secs(400);
    core.handle(throttled(second, Some(wait)), late);
    let after = core.handle(Event::Tick, late + wait);
    let (_, read, all) = answer_reads(&mut core, after, late + wait, places(&[]));
    assert_eq!(read.len(), 2);
    let mut names = [first, second].map(name_of);
    names.sort_unstable();
    assert_eq!(alerts(&all), [&unchecked(&names.join(", "), 472)]);
}
