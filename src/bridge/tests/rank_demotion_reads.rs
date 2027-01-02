use super::auto_rank_runs::{logged_in_with, read_list};
use super::coleweight::{asked, coleweight, throttled};
use super::coleweight_ranks::{member_elite_officer, promotions};
use super::coleweight_rounds::round;
use super::fun::steve_types;
use super::game_lines::GUILD_MASTER;
use super::rank_graces::Read::*;
use super::rank_graces::{DAY, Read, answer, carls_grace, demoting, graces, list_with};
use super::*;

const HOUR: Duration = Duration::from_secs(3_600);
// The first run, in seconds after the wall clock of settings(). The grace periods end an hour
// before it.
const RUN: u64 = 5 * 3_600 + 2;
const NOBODY: [&str; 0] = [];

// The leaderboards read every member at the login and a day later, and automatic ranks run 5
// hours after each round. Steve is an officer and Carl is Elite, and both had their week.
struct Guild {
    core: Core,
    // The start of the first round.
    first: Instant,
}

impl Guild {
    // The first round reads this.
    fn new(reads: &[(PlayerUuid, Read)]) -> Self {
        let (settings, kept) = demoting(member_elite_officer());
        let ranks = [(STEVE, "Officer", 100), (CARL, "Elite", 5_000)];
        let kept = Kept {
            ranks_adopted: true,
            given_ranks: ranks
                .map(|(uuid, rank, _)| GivenRank {
                    uuid,
                    rank: rank.into(),
                })
                .into(),
            grace_periods: ranks
                .map(|(uuid, rank, place)| GracePeriod {
                    uuid,
                    rank: rank.into(),
                    place,
                    ..carls_grace(RUN - 3_600, None)
                })
                .into(),
            last_rank_run: Some(wall(RUN) - DAY),
            ..kept
        };
        let start = (settings.with_coleweight_leaderboards(true), kept);
        let list = list_with("Officer", "Elite");
        let (mut core, now, started) = logged_in_with(start, &GUILD_MASTER, list);
        round(&mut core, started, now, |uuid| answer(uuid, reads));
        Guild {
            core,
            first: now - Duration::from_secs(2),
        }
    }

    fn next_round(&mut self, reads: &[(PlayerUuid, Read)]) {
        let at = self.first + DAY;
        let started = self.core.handle(Event::Tick, at);
        round(&mut self.core, started, at, |uuid| answer(uuid, reads));
    }

    // The run of this day, from 0, up to the first read.
    fn run(&mut self, day: u32) -> (Instant, Vec<Action>) {
        let at = self.first + HOUR * 5 + DAY * day;
        let started = self.core.handle(Event::Tick, at);
        let list = list_with("Officer", "Elite");
        read_list(&mut self.core, started, at, list)
    }

    // The run of day 0, in which ninjune.dev shows this for the one member whom it reads again.
    fn run_and_read(&mut self, uuid: PlayerUuid, shows: Read) -> Vec<Action> {
        let (at, listed) = self.run(0);
        assert_eq!(asked(&listed), [coleweight(uuid)]);
        assert_eq!(promotions(&listed), NOBODY);
        self.core.handle(answer(uuid, &[(uuid, shows)]), at)
    }
}

#[test]
fn a_demotion_does_not_rest_on_the_place_of_a_round_hours_ago() {
    let officer = Place(100);
    for (kept, shows, lines) in [
        (Place(5_431), Place(5_000), &[][..]),
        (Hidden, Place(5_000), &[]),
        (Place(5_431), Place(5_432), &["Carl Member"]),
        (Hidden, Hidden, &["Carl Member"]),
    ] {
        let mut guild = Guild::new(&[(STEVE, officer), (CARL, kept)]);
        let ran = guild.run_and_read(CARL, shows);
        assert_eq!(promotions(&ran), lines);
    }
}

// A hidden API moves Steve down one rank, and a missed place to the rank whose place he meets.
#[test]
fn the_new_read_decides_which_rank_the_member_moves_to() {
    for (kept, shows, line) in [
        (Hidden, Place(5_001), "Steve Member"),
        (Place(5_001), Hidden, "Steve Elite"),
        (Place(5_001), Place(4_999), "Steve Elite"),
    ] {
        let mut guild = Guild::new(&[(STEVE, kept)]);
        let ran = guild.run_and_read(STEVE, shows);
        assert_eq!(promotions(&ran), [line]);
    }
}

#[test]
fn a_place_met_right_before_the_demotion_counts_as_the_first_good_run() {
    let mut guild = Guild::new(&[(CARL, Hidden)]);
    let ran = guild.run_and_read(CARL, Place(5_000));
    let once = carls_grace(RUN - 3_600, Some(RUN));
    // Steve's place was met in the round.
    let steve = |row: &GracePeriod| row.uuid == STEVE;
    let mut rows = graces(&ran).remove(0).0;
    rows.retain(|row| !steve(row));
    assert_eq!(rows, [once]);
    guild.next_round(&[]);
    let (_, next) = guild.run(1);
    let (_, removed) = graces(&next).remove(0);
    assert!(removed.contains(&CARL), "{next:?}");
}

#[test]
fn a_failed_read_right_before_the_demotion_makes_it_wait_for_the_next_run() {
    let lost = [(CARL, Place(5_431))];
    let mut guild = Guild::new(&lost);
    let ran = guild.run_and_read(CARL, Fails);
    assert_eq!(promotions(&ran), NOBODY);
    guild.next_round(&lost);
    let (at, next) = guild.run(1);
    assert_eq!(asked(&next), [coleweight(CARL)]);
    let ran = guild.core.handle(answer(CARL, &lost), at);
    assert_eq!(promotions(&ran), ["Carl Member"]);
}

// A run waits at most 5 minutes for the throttles.
#[test]
fn a_demotion_waits_for_a_throttle_and_after_a_long_one_for_the_next_run() {
    for (wait, reads) in [
        (Duration::from_secs(90), &[coleweight(CARL)][..]),
        (HOUR, &[]),
    ] {
        let mut guild = Guild::new(&[(CARL, Hidden)]);
        let before = guild.first + HOUR * 5 - Duration::from_secs(1);
        let shown = guild.core.handle(steve_types("!cw"), before);
        assert_eq!(asked(&shown), [coleweight(STEVE)]);
        guild.core.handle(throttled(STEVE, Some(wait)), before);
        let (at, listed) = guild.run(0);
        assert_eq!((asked(&listed), promotions(&listed)), (vec![], vec![]));
        let mut later = Vec::new();
        for second in 1..=100 {
            later.extend(
                guild
                    .core
                    .handle(Event::Tick, at + Duration::from_secs(second)),
            );
        }
        assert_eq!(asked(&later), reads);
        assert_eq!(promotions(&later), NOBODY);
    }
}

// The round reads that Carl lost his place, but not the places of Alex and Bob. A throttle of an
// hour then fails both at once in the run.
fn run_in_a_long_throttle() -> (Guild, Vec<Action>) {
    let mut guild = Guild::new(&[(CARL, Place(5_431)), (ALEX, Fails), (BOB, Fails)]);
    let (at, listed) = guild.run(0);
    let [Fetch::Coleweight(first)] = asked(&listed)[..] else {
        panic!("{listed:?}");
    };
    // Control: a missing place is read first.
    assert!([ALEX, BOB].contains(&first));
    assert_eq!(promotions(&listed), NOBODY);
    let ran = guild.core.handle(throttled(first, Some(HOUR)), at);
    (guild, ran)
}

#[test]
fn a_long_throttle_while_places_are_missing_demotes_nobody_by_an_old_place() {
    // Control: with every other place known, the run reads Carl again first.
    let mut guild = Guild::new(&[(CARL, Place(5_431))]);
    let (_, listed) = guild.run(0);
    assert_eq!(asked(&listed), [coleweight(CARL)]);
    let (_, ran) = run_in_a_long_throttle();
    assert_eq!(asked(&ran), []);
    assert_eq!(promotions(&ran), NOBODY);
    // The new read of Carl failed too.
    let shown = format!("{ran:?}");
    assert!(
        shown.contains("couldn't check the Coleweight of Alex, Bob, Carl, so they stay"),
        "{shown}"
    );
}

#[test]
fn the_run_after_a_long_throttle_reads_the_place_again_and_demotes() {
    for (shows, lines) in [(Place(5_432), &["Carl Member"][..]), (Place(5_000), &[])] {
        let (mut guild, ran) = run_in_a_long_throttle();
        assert_eq!(promotions(&ran), NOBODY);
        guild.next_round(&[(CARL, Place(5_431))]);
        let (at, next) = guild.run(1);
        assert_eq!(asked(&next), [coleweight(CARL)]);
        assert_eq!(promotions(&next), NOBODY);
        let ran = guild.core.handle(answer(CARL, &[(CARL, shows)]), at);
        assert_eq!(promotions(&ran), lines);
    }
}

// The round reads that Carl lost his place, but not the place of Alex. Alex types !cw right before
// the run, so the run gets the kept answer about them at once.
fn run_with_a_kept_answer() -> (Guild, Instant, Vec<Action>) {
    let mut guild = Guild::new(&[(CARL, Place(5_431)), (ALEX, Fails)]);
    let before = guild.first + HOUR * 5 - Duration::from_secs(5);
    let shown = guild.core.handle(super::fun::alex_types("!cw"), before);
    // Control: the bridge did not know Alex's place.
    assert_eq!(asked(&shown), [coleweight(ALEX)]);
    guild.core.handle(answer(ALEX, &[]), before);
    let (at, listed) = guild.run(0);
    (guild, at, listed)
}

#[test]
fn a_kept_answer_for_the_last_missing_place_demotes_nobody_by_an_old_place() {
    let (_, _, listed) = run_with_a_kept_answer();
    assert_eq!((asked(&listed), promotions(&listed)), (vec![], vec![]));
}

#[test]
fn the_run_goes_on_after_a_kept_answer_with_the_new_read_of_the_lost_place() {
    for (shows, lines) in [(Place(5_432), &["Carl Member"][..]), (Place(5_000), &[])] {
        let (mut guild, at, listed) = run_with_a_kept_answer();
        assert_eq!(promotions(&listed), NOBODY);
        let at = at + Duration::from_secs(2);
        let read = guild.core.handle(Event::Tick, at);
        assert_eq!(asked(&read), [coleweight(CARL)]);
        assert_eq!(promotions(&read), NOBODY);
        let ran = guild.core.handle(answer(CARL, &[(CARL, shows)]), at);
        assert_eq!(promotions(&ran), lines);
    }
}
