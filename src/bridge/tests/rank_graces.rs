use super::auto_rank_runs::{logged_in_with, on, read_list};
use super::auto_ranks::{joined_days_ago, rule};
use super::coleweight::{GOOD, at_place, coleweight, has_none, hidden};
use super::coleweight_ranks::{answer_reads, member_elite_officer, placed, promotions};
use super::game_lines::GUILD_MASTER;
use super::kept_guild_ranks::{all_three, with_ranks};
use super::lookups::answered;
use super::members_page::{list_of, listed};
use super::rank_demotions::given;
use super::*;

pub(super) const DAY: Duration = Duration::from_secs(86_400);
// Seconds from the wall clock of settings() to a week after the first run.
pub(super) const WEEK_LATER: u64 = 604_802;

// What ninjune.dev answers for a member.
#[derive(Debug, Clone, Copy)]
pub(super) enum Read {
    Place(u32),
    Hidden,
    NoColeweight,
    Fails,
}
use Read::*;

// A guild where Steve is an officer, Carl is Elite, and Alex and Bob are members, with
// demotions for a lost place on. The first run starts with the login.
pub(super) struct Guild {
    pub(super) core: Core,
    // The start of the first run, 2 seconds after the wall clock of settings().
    pub(super) first: Instant,
    pub(super) steve: &'static str,
    pub(super) carl: &'static str,
    // The actions of the login, until the first run takes them.
    started: Vec<Action>,
    // The end of the last run.
    pub(super) now: Instant,
}

pub(super) fn demoting(rules: Vec<RankRule>) -> (Settings, Kept) {
    let (settings, kept) = on(rules);
    let settings = settings.with_coleweight(true).with_demote_lost_place(true);
    (settings, kept)
}

pub(super) fn list_with(steve: &str, carl: &str) -> Vec<Event> {
    let mut rows = vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
    ];
    for rank in ["Officer", "Elite", "Member"] {
        let mut names: Vec<&str> = [("Steve", steve), ("Carl", carl)]
            .into_iter()
            .filter_map(|(name, held)| (held == rank).then_some(name))
            .collect();
        if rank == "Member" {
            names.extend(["Alex", "Bob"]);
        }
        if !names.is_empty() {
            rows.push(line(&format!("                             -- {rank} --")));
            let shown: String = names.iter().map(|name| format!("{name} ●  ")).collect();
            rows.push(listed(&shown, &vec![false; names.len()]));
        }
    }
    list_of(rows)
}

// Members without an answer here meet the place of the rank that they start with, and no higher
// one.
pub(super) fn answer(uuid: PlayerUuid, reads: &[(PlayerUuid, Read)]) -> Event {
    let usual = match uuid {
        STEVE => Place(1),
        CARL => Place(1_000),
        _ => Place(17_745),
    };
    let read = reads.iter().find(|(player, _)| *player == uuid);
    match read.map_or(usual, |(_, read)| *read) {
        Place(place) => fetched(coleweight(uuid), &at_place(place)),
        Hidden => fetched(coleweight(uuid), &hidden()),
        NoColeweight => has_none(uuid),
        Fails => answered(coleweight(uuid), 502, GOOD),
    }
}

impl Guild {
    pub(super) fn new(rules: Vec<RankRule>) -> Self {
        Self::with(demoting(rules), "Officer", "Elite")
    }

    pub(super) fn with(start: (Settings, Kept), steve: &'static str, carl: &'static str) -> Self {
        let (core, now, started) = logged_in_with(start, &GUILD_MASTER, list_with(steve, carl));
        Guild {
            core,
            first: now - Duration::from_secs(2),
            steve,
            carl,
            started,
            now,
        }
    }

    // The run of this day, from 0.
    pub(super) fn run(&mut self, day: u32, reads: &[(PlayerUuid, Read)]) -> Vec<Action> {
        let (start, started) = match day {
            0 => (self.now, std::mem::take(&mut self.started)),
            day => {
                let start = self.first + DAY * day;
                (start, self.core.handle(Event::Tick, start))
            }
        };
        self.run_on(start, started, reads)
    }

    // The run that these actions started.
    pub(super) fn run_on(
        &mut self,
        start: Instant,
        started: Vec<Action>,
        reads: &[(PlayerUuid, Read)],
    ) -> Vec<Action> {
        let list = list_with(self.steve, self.carl);
        let (mut all, started): (Vec<Action>, _) =
            (started.into_iter()).partition(|action| matches!(action, Action::Save(_)));
        let (later, listed) = read_list(&mut self.core, started, start, list);
        let (end, _, ran) = answer_reads(&mut self.core, listed, later, |uuid| answer(uuid, reads));
        self.now = end;
        all.extend(ran);
        all
    }

    // The actions of the login, when no run needs them.
    pub(super) fn started(&mut self) -> Vec<Action> {
        std::mem::take(&mut self.started)
    }

    // A line of the game after the last run.
    pub(super) fn line(&mut self, text: &str) -> Vec<Action> {
        self.core.handle(line(text), self.now)
    }
}

pub(super) fn carl_at(read: Read) -> [(PlayerUuid, Read); 1] {
    [(CARL, read)]
}

// The grace period of Carl's rank Elite, with times in seconds after the wall clock.
pub(super) fn carls_grace(until: u64, met: Option<u64>) -> GracePeriod {
    GracePeriod {
        uuid: CARL,
        rank: "Elite".into(),
        place: 5_000,
        until: wall(until),
        met: met.map(wall),
    }
}

type Graces = Vec<(Vec<GracePeriod>, Vec<PlayerUuid>)>;

// The rows that each save of the grace periods writes and removes.
pub(super) fn graces(actions: &[Action]) -> Graces {
    (actions.iter())
        .filter_map(|action| match action {
            Action::Save(Part::GracePeriods(changes)) => {
                Some((changes.written.clone(), changes.removed.clone()))
            }
            _ => None,
        })
        .collect()
}

pub(super) fn none() -> Graces {
    vec![]
}

pub(super) fn written(grace: GracePeriod) -> Graces {
    vec![(vec![grace], vec![])]
}

pub(super) fn ended(uuid: PlayerUuid) -> Graces {
    vec![(vec![], vec![uuid])]
}

const NOBODY: [&str; 0] = [];

#[test]
fn a_run_starts_a_week_of_grace_for_a_lost_place_and_for_a_hidden_api() {
    let mut guild = Guild::new(member_elite_officer());
    let reads = [(STEVE, Hidden), (CARL, Place(5_001))];
    let ran = guild.run(0, &reads);
    let steve = GracePeriod {
        uuid: STEVE,
        rank: "Officer".into(),
        place: 100,
        until: wall(WEEK_LATER),
        met: None,
    };
    let rows = vec![carls_grace(WEEK_LATER, None), steve];
    assert_eq!(graces(&ran), [(rows, vec![])]);
    assert_eq!(promotions(&ran), NOBODY);
}

#[test]
fn a_met_place_and_a_failed_read_start_no_grace_period() {
    let mut guild = Guild::new(member_elite_officer());
    let reads = [(STEVE, Fails), (CARL, Place(5_000))];
    assert_eq!(graces(&guild.run(0, &reads)), none());
}

// The bridge account is the Guild Master, whose rank it cannot take from anybody.
#[test]
fn the_bridge_account_gets_no_grace_period_and_no_stored_rank() {
    let account = members_page::BRIDGE_ACCOUNT;
    let master = rule("Guild Master", None, Some(1), None);
    for master in [placed("Guild Master", 1), master] {
        let mut guild = Guild::new(vec![rule("Member", None, None, None), master]);
        let ran = guild.run(0, &[(account, Hidden)]);
        assert_eq!(graces(&ran), none());
        let stored = given(&ran).into_iter().flat_map(|(written, _)| written);
        assert_eq!(stored.filter(|rank| rank.uuid == account).count(), 0);
    }
}

#[test]
fn while_the_switch_is_off_a_lost_place_starts_nothing() {
    let (settings, kept) = demoting(member_elite_officer());
    let off = (settings.with_demote_lost_place(false), kept);
    let mut guild = Guild::with(off, "Officer", "Elite");
    let ran = guild.run(0, &carl_at(Place(5_001)));
    assert_eq!(graces(&ran), none());
    let kept_state = |action: &&Action| {
        matches!(
            action,
            Action::Save(Part::GivenRanks(_) | Part::RanksAdopted(_))
        )
    };
    assert_eq!(ran.iter().filter(kept_state).count(), 0);
}

#[test]
fn two_good_runs_in_a_row_end_the_grace_period() {
    let mut guild = Guild::new(member_elite_officer());
    guild.run(0, &carl_at(Place(5_001)));
    // The period goes on as it is.
    assert_eq!(graces(&guild.run(1, &carl_at(Hidden))), none());
    let once = carls_grace(WEEK_LATER, Some(172_802));
    assert_eq!(graces(&guild.run(2, &carl_at(Place(5_000)))), written(once));
    assert_eq!(graces(&guild.run(3, &carl_at(Place(5_000)))), ended(CARL));
    // A new loss gets a new week.
    let again = guild.run(4, &carl_at(Place(5_001)));
    let grace = carls_grace(345_602 + 604_800, None);
    assert_eq!(graces(&again), written(grace));
}

#[test]
fn a_run_that_misses_the_place_between_two_good_ones_starts_the_count_again() {
    let mut guild = Guild::new(member_elite_officer());
    guild.run(0, &carl_at(Place(5_001)));
    guild.run(1, &carl_at(Place(5_000)));
    let missed = guild.run(2, &carl_at(Place(5_001)));
    assert_eq!(graces(&missed), written(carls_grace(WEEK_LATER, None)));
    let good = guild.run(3, &carl_at(Place(5_000)));
    let once = carls_grace(WEEK_LATER, Some(259_202));
    assert_eq!(graces(&good), written(once));
}

#[test]
fn a_failed_read_neither_counts_as_a_good_run_nor_breaks_the_row() {
    let mut guild = Guild::new(member_elite_officer());
    guild.run(0, &carl_at(Place(5_001)));
    guild.run(1, &carl_at(Place(5_000)));
    assert_eq!(graces(&guild.run(2, &carl_at(Fails))), none());
    assert_eq!(graces(&guild.run(3, &carl_at(Place(5_000)))), ended(CARL));
}

#[test]
fn a_place_met_on_day_seven_keeps_the_period_open_for_the_second_run() {
    for (day_8, line) in [(Place(5_000), None), (Place(5_001), Some("Carl Member"))] {
        let mut guild = Guild::new(member_elite_officer());
        guild.run(0, &carl_at(Place(5_001)));
        let day_7 = guild.run(7, &carl_at(Place(5_000)));
        assert_eq!(promotions(&day_7), NOBODY);
        let once = carls_grace(WEEK_LATER, Some(604_802));
        assert_eq!(graces(&day_7), written(once));
        let ran = guild.run(8, &carl_at(day_8));
        assert_eq!(promotions(&ran), Vec::from_iter(line));
        if line.is_none() {
            assert_eq!(graces(&ran), ended(CARL));
        }
    }
}

#[test]
fn after_seven_days_a_member_moves_to_the_next_lower_rank_whose_place_they_meet() {
    for (place, line) in [(5_000, "Steve Elite"), (5_001, "Steve Member")] {
        let mut guild = Guild::new(member_elite_officer());
        let reads = [(STEVE, Place(place))];
        guild.run(0, &reads);
        assert_eq!(promotions(&guild.run(6, &reads)), NOBODY);
        assert_eq!(promotions(&guild.run(7, &reads)), [line]);
    }
}

// Elite asks for experience that Steve does not have, and for no place.
#[test]
fn a_lower_rank_without_a_place_counts_as_met_whatever_else_it_asks_for() {
    let rules = vec![
        rule("Member", None, None, None),
        rule("Elite", Some(1_000_000), None, None),
        placed("Officer", 100),
    ];
    let reads = [(STEVE, Place(101))];
    let mut guild = Guild::new(rules);
    guild.run(0, &reads);
    assert_eq!(promotions(&guild.run(7, &reads)), ["Steve Elite"]);
}

#[test]
fn a_failed_read_after_seven_days_makes_the_demotion_wait() {
    let mut guild = Guild::new(member_elite_officer());
    guild.run(0, &carl_at(Place(5_001)));
    assert_eq!(promotions(&guild.run(7, &carl_at(Fails))), NOBODY);
    let ran = guild.run(8, &carl_at(Place(5_001)));
    assert_eq!(promotions(&ran), ["Carl Member"]);
}

#[test]
fn a_hidden_api_moves_a_member_down_one_rank_a_week() {
    // Nobody is an officer after the first demotion.
    let start = with_ranks(demoting(member_elite_officer()), all_three());
    let mut guild = Guild::with(start, "Officer", "Elite");
    let reads = [(STEVE, Hidden)];
    guild.run(0, &reads);
    assert_eq!(promotions(&guild.run(7, &reads)), ["Steve Elite"]);
    guild.line("[VIP] Steve was demoted from Officer to Elite");
    guild.steve = "Elite";
    let second = guild.run(8, &reads);
    let elite = GracePeriod {
        uuid: STEVE,
        ..carls_grace(691_202 + 604_800, None)
    };
    assert_eq!(graces(&second), written(elite));
    assert_eq!(promotions(&guild.run(14, &reads)), NOBODY);
    assert_eq!(promotions(&guild.run(15, &reads)), ["Steve Member"]);
}

#[test]
fn a_member_whom_the_run_promotes_gets_no_grace_period() {
    let rules = vec![
        rule("Member", None, None, None),
        placed("Elite", 5_000),
        rule("Officer", None, Some(200), None),
    ];
    let (settings, kept) = demoting(rules);
    let join_dates = joined_days_ago(&[(CARL, 231), (ALEX, 100), (BOB, 100)]);
    let start = (settings, Kept { join_dates, ..kept });
    let mut guild = Guild::with(start, "Officer", "Elite");
    let ran = guild.run(0, &carl_at(Hidden));
    assert_eq!(promotions(&ran), ["Carl Officer"]);
    assert_eq!(graces(&ran), none());
}

#[test]
fn a_promotion_goes_out_before_a_demotion() {
    let mut guild = Guild::new(member_elite_officer());
    guild.run(0, &carl_at(Hidden));
    let reads = [(CARL, Hidden), (BOB, Place(9))];
    let ran = guild.run(7, &reads);
    assert_eq!(promotions(&ran), ["Bob Officer", "Carl Member"]);
}
