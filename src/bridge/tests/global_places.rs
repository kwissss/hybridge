use super::auto_rank_runs::{logged_in, logged_in_with, read, read_list};
use super::auto_ranks::{members, ranked_list};
use super::coleweight::{GOOD, asked, coleweight, has_none, throttled};
use super::coleweight_ranks::{
    answer_reads, member_elite_officer, promotions, unchecked, with_coleweight,
};
use super::coleweight_rounds::{COSTS, both_on, costs, leaderboards_on, placed_alex, round};
use super::game_lines::GUILD_MASTER;
use super::lookups::answered;
use super::members_page::feed;
use super::panel::{member_press, panel_of, panel_press, text};
use super::rank_graces::{DAY, carls_grace, demoting, list_with};
use super::*;

fn saved_places(actions: &[Action]) -> Vec<&Vec<CheckedPlace>> {
    (actions.iter())
        .filter_map(|action| match action {
            Action::Save(Part::Coleweight(ColeweightChange::Places(places))) => Some(places),
            _ => None,
        })
        .collect()
}

// The member whom these actions read.
fn one_read(actions: &[Action]) -> PlayerUuid {
    match asked(actions)[..] {
        [Fetch::Coleweight(uuid)] => uuid,
        _ => panic!("one read: {actions:?}"),
    }
}

// The last round started a day before this second of the wall clock.
fn round_due_at(second: u64, kept: Kept) -> Kept {
    Kept {
        coleweight: ColeweightHistory {
            last_round: Some(wall(second) - DAY),
            ..ColeweightHistory::default()
        },
        ..kept
    }
}

fn open_page(core: &mut Core, now: Instant) -> Vec<Action> {
    let open = member_press("open:auto_ranks", &[], &[ADMIN_ROLE], false, "t1");
    core.handle(open, now)
}

fn preview(core: &mut Core, now: Instant) -> Vec<Action> {
    core.handle(panel_press("auto_ranks:save", &[], "b1"), now)
}

#[test]
fn a_run_after_a_restart_takes_the_places_that_the_round_saved_with_its_start() {
    let (mut core, now, started) = logged_in((leaderboards_on(), members(vec![])));
    let end = round(&mut core, started, now, placed_alex);
    let saved = saved_places(&end.actions);
    let place_of = |uuid, place| CheckedPlace {
        uuid,
        at: wall(2),
        place: Some(place),
    };
    let expected = vec![
        place_of(STEVE, 17_745),
        place_of(ALEX, 5_000),
        place_of(BOB, 17_745),
        place_of(CARL, 17_745),
    ];
    assert_eq!(saved, [&expected]);

    let (settings, kept) = both_on();
    let kept = Kept {
        coleweight: ColeweightHistory {
            last_round: Some(wall(2)),
            places: expected,
            ..ColeweightHistory::default()
        },
        ..kept
    };
    let restarted = settings.with_wall_start(wall(5 * 3_600));
    let (mut core, now, started) = logged_in((restarted, kept));
    let (later, listed) = read(&mut core, started, now);
    let (_, reads, all) = answer_reads(&mut core, listed, later, placed_alex);
    assert_eq!(reads, []);
    assert_eq!(promotions(&all), ["Alex Elite"]);
}

#[test]
fn a_round_saves_no_place_for_a_member_without_a_coleweight() {
    let (mut core, now, started) = logged_in((leaderboards_on(), members(vec![])));
    let end = round(&mut core, started, now, |uuid| match uuid {
        CARL => has_none(CARL),
        uuid => fetched(coleweight(uuid), GOOD),
    });
    let saved: Vec<PlayerUuid> = (saved_places(&end.actions).into_iter().flatten())
        .map(|row| row.uuid)
        .collect();
    assert_eq!(saved, [STEVE, ALEX, BOB]);
}

#[test]
fn a_preview_during_a_round_reads_nobody_and_the_round_reads_a_failed_member_only_once() {
    let rules = members(member_elite_officer());
    let (mut core, now, _) = logged_in((leaderboards_on(), rules));
    // The first cost table is on the way, so nothing but the round holds up a read.
    open_page(&mut core, now);
    assert_eq!(asked(&preview(&mut core, now)), []);
    core.handle(panel_press("auto_ranks:cancel", &[], "b2"), now);
    let first = one_read(&core.handle(costs(COSTS), now));
    core.handle(answered(coleweight(first), 502, ""), now);
    let shown = preview(&mut core, now);
    assert_eq!(asked(&shown), []);
    let panel = text(panel_of(&shown));
    assert!(
        panel.ends_with(
            "-# Coleweight places read for 1 of 4. The list fills in as they come.\n\
             -# Couldn't check the Coleweight of 1 member, so they stay at their rank."
        ),
        "{panel}"
    );
    let (mut at, mut last) = (now, vec![]);
    for _ in 0..3 {
        at += Duration::from_secs(2);
        let uuid = one_read(&core.handle(Event::Tick, at));
        assert_ne!(uuid, first);
        last = core.handle(placed_alex(uuid), at);
    }
    assert_eq!(asked(&last), [Fetch::ColeweightCosts]);
}

#[test]
fn a_read_that_a_preview_sent_before_a_run_counts_from_the_start_of_the_run() {
    let (settings, kept) = with_coleweight((
        settings().with_auto_ranks(true),
        members(member_elite_officer()),
    ));
    let kept = Kept {
        // The run is due 28 seconds after the login.
        last_rank_run: Some(wall(30) - DAY),
        ..kept
    };
    let (mut core, now, _) = logged_in((settings, kept));
    let login = now - Duration::from_secs(2);
    let previewed = now + Duration::from_secs(10);
    open_page(&mut core, previewed);
    let first = one_read(&preview(&mut core, previewed));
    let start = login + Duration::from_secs(28);
    let started = core.handle(Event::Tick, start);
    assert!(started.contains(&Action::Save(Part::LastRankRun(None))));
    assert_eq!(asked(&started), []);
    let (later, listed) = read(&mut core, started, start);
    assert_eq!(asked(&listed), []);
    let answer = core.handle(placed_alex(first), later);
    let (at, rest, _) = answer_reads(&mut core, answer, later, placed_alex);
    assert_eq!(rest.len(), 3);
    core.handle(panel_press("auto_ranks:cancel", &[], "b2"), at);

    // The read went out more than a day ago here, but the run started less than a day ago.
    let early = previewed + DAY - Duration::from_secs(1);
    let opened = open_page(&mut core, early);
    let (later, _) = read(&mut core, opened, early);
    assert!(later > previewed + DAY && later < start + DAY);
    assert_eq!(asked(&preview(&mut core, later)), []);
    core.handle(panel_press("auto_ranks:cancel", &[], "b3"), later);
    let next = core.handle(Event::Tick, start + DAY);
    let (later, listed) = read(&mut core, next, start + DAY);
    let (_, again, _) = answer_reads(&mut core, listed, later, placed_alex);
    assert_eq!(again.len(), 4);
    assert!(again.contains(&first));
}

// The round waited 400 seconds for its throttles, and the second one has 200 seconds left. The
// run reads Carl again before it demotes him, and the 5 minutes of both are used up.
#[test]
fn a_long_throttle_ends_a_run_and_its_round_together() {
    let (settings, kept) = demoting(member_elite_officer());
    let kept = Kept {
        ranks_adopted: true,
        given_ranks: vec![GivenRank {
            uuid: CARL,
            rank: "Elite".into(),
        }],
        grace_periods: vec![carls_grace(1, None)],
        coleweight: ColeweightHistory {
            places: vec![CheckedPlace {
                uuid: CARL,
                at: wall(0),
                place: Some(5_431),
            }],
            ..ColeweightHistory::default()
        },
        ..kept
    };
    let start = (settings.with_coleweight_leaderboards(true), kept);
    let list = || list_with("Officer", "Elite");
    let (mut core, now, started) = logged_in_with(start, &GUILD_MASTER, list());
    let (now, _) = read_list(&mut core, started, now, list());
    let wait = Duration::from_secs(200);
    let first = one_read(&core.handle(costs(COSTS), now));
    core.handle(throttled(first, Some(wait)), now);
    let second = one_read(&core.handle(Event::Tick, now + wait));
    let mut ended = core.handle(throttled(second, Some(wait)), now + wait);
    for second in 1..=2 {
        ended.extend(core.handle(Event::Tick, now + wait + Duration::from_secs(second)));
    }
    assert_eq!(saved_places(&ended).len(), 1);
    let names = "Alex, Bob, Carl, Steve";
    assert!(ended.contains(&unchecked(names, 211)), "{ended:?}");

    let mut after = ended;
    for second in 3..=400 {
        after.extend(core.handle(Event::Tick, now + wait + Duration::from_secs(second)));
    }
    assert_eq!(asked(&after), []);
    assert_eq!(promotions(&after), Vec::<&str>::new());
}

#[test]
fn a_round_that_ends_because_the_leaderboards_or_coleweight_turn_off_saves_no_places() {
    for switch in ["leaderboards", "enabled"] {
        let (mut core, now, _) = logged_in((leaderboards_on(), members(vec![])));
        let first = one_read(&core.handle(costs(COSTS), now));
        core.handle(placed_alex(first), now);
        let open = member_press("open:commands", &[], &[ADMIN_ROLE], false, "t9");
        core.handle(open, now);
        let toggle = format!("toggle:coleweight.{switch}");
        let mut all = core.handle(panel_press(&toggle, &[], "b9"), now);
        for second in 1..=60 {
            all.extend(core.handle(Event::Tick, now + Duration::from_secs(second)));
        }
        assert_eq!(asked(&all), [], "{switch}");
        let nothing: Vec<&Vec<CheckedPlace>> = vec![];
        assert_eq!(saved_places(&all), nothing, "{switch}");
    }
}

#[test]
fn a_round_and_a_run_that_are_due_on_the_same_tick_read_each_member_once() {
    let (settings, kept) = both_on();
    let kept = Kept {
        // Both are due at second 30 of the wall clock, and the login ends at second 4.
        last_rank_run: Some(wall(30) - DAY),
        ..round_due_at(30, kept)
    };
    let (mut core, now, _) = logged_in((settings, kept));
    let due = now + Duration::from_secs(26);
    let mut started = core.handle(Event::Tick, due);
    assert!(started.contains(&Action::Save(Part::LastRankRun(None))));
    assert!(started.contains(&Action::SendInGame("g members".into())));
    started.extend(feed(&mut core, ranked_list(), due));
    let end = round(&mut core, started, due, placed_alex);
    assert_eq!(end.read, coleweight_rounds::MEMBERS);
    // The cost table, four members, and the cost table again.
    assert_eq!(asked(&end.actions).len(), 6);
    assert_eq!(promotions(&end.actions), ["Alex Elite"]);
}

#[test]
fn a_round_that_is_due_during_the_read_of_a_preview_starts_after_that_answer() {
    let kept = round_due_at(30, members(member_elite_officer()));
    let (mut core, now, _) = logged_in((leaderboards_on(), kept));
    open_page(&mut core, now);
    let first = one_read(&preview(&mut core, now));
    let due = now + Duration::from_secs(26);
    assert_eq!(asked(&core.handle(Event::Tick, due)), []);
    let at = due + Duration::from_secs(5);
    let started = core.handle(placed_alex(first), at);
    assert_eq!(asked(&started), [Fetch::ColeweightCosts]);
    // The answer from before the cost table does not count for the round.
    assert_eq!(
        round(&mut core, started, at, placed_alex).read,
        coleweight_rounds::MEMBERS
    );
}

// The run waited 200 seconds for its throttle, and the round waits 5 minutes for its own.
#[test]
fn a_round_that_starts_during_a_run_reads_failed_members_again_and_has_the_whole_wait() {
    let (settings, kept) = both_on();
    let (mut core, now, started) = logged_in((settings, round_due_at(100, kept)));
    let (later, listed) = read(&mut core, started, now);
    let failed = one_read(&listed);
    core.handle(answered(coleweight(failed), 502, ""), later);
    let later = later + Duration::from_secs(2);
    let second = one_read(&core.handle(Event::Tick, later));
    let wait = Duration::from_secs(200);
    core.handle(throttled(second, Some(wait)), later);
    let start = later + wait;
    let started = core.handle(Event::Tick, start);
    assert_eq!(asked(&started), [Fetch::ColeweightCosts]);

    let third = one_read(&core.handle(costs(COSTS), start));
    let wait = Duration::from_secs(300);
    core.handle(throttled(third, Some(wait)), start);
    let (mut at, mut read, mut last) = (start + wait, vec![third], vec![]);
    for _ in 0..3 {
        let uuid = one_read(&core.handle(Event::Tick, at));
        read.push(uuid);
        last = core.handle(placed_alex(uuid), at);
        at += Duration::from_secs(2);
    }
    read.sort();
    assert_eq!(read, coleweight_rounds::MEMBERS);
    assert_eq!(asked(&last), [Fetch::ColeweightCosts]);
}

#[test]
fn nextrank_with_an_unchanged_place_does_not_keep_the_next_run_from_reading_the_member() {
    let (mut core, now, started) =
        logged_in(with_coleweight(auto_rank_runs::on(member_elite_officer())));
    let start = now - Duration::from_secs(2);
    let same = |uuid| fetched(coleweight(uuid), &coleweight::at_place(17_745));
    let (later, listed) = read(&mut core, started, now);
    let (_, first, _) = answer_reads(&mut core, listed, later, same);
    assert_eq!(first.len(), 4);

    let noon = start + Duration::from_secs(12 * 3_600);
    let shown = core.handle(next_ranks::asked("Alex"), noon);
    assert_eq!(asked(&shown), [coleweight(ALEX)]);
    core.handle(same(ALEX), noon);

    let started = core.handle(Event::Tick, start + DAY);
    let (later, listed) = read(&mut core, started, start + DAY);
    let (_, mut again, _) = answer_reads(&mut core, listed, later, same);
    again.sort();
    assert_eq!(again, coleweight_rounds::MEMBERS);
}
