use super::auto_rank_runs::read_list;
use super::auto_ranks::rule;
use super::coleweight::asked;
use super::coleweight_ranks::{member_elite_officer, placed, promotions};
use super::coleweight_rounds::round;
use super::panel::{member_press, panel_press};
use super::rank_demotions::given;
use super::rank_graces::Read::*;
use super::rank_graces::{
    DAY, Guild, WEEK_LATER, answer, carl_at, carls_grace, demoting, ended, graces, list_with, none,
    written,
};
use super::*;

const HALF_A_DAY: Duration = Duration::from_secs(43_200);

// Half a day after the first run, an admin gives Elite these conditions and confirms them. The
// places of that run still count for the preview, and the confirmed rules start a run at once.
pub(super) fn elite_asks_for(guild: &mut Guild, conditions: &[&str; 4]) -> Vec<Action> {
    let at = guild.first + HALF_A_DAY;
    let presses = [
        member_press("open:auto_ranks", &[], &[ADMIN_ROLE], false, "t1"),
        panel_press("auto_ranks:conditions:Elite", conditions, "b1"),
        panel_press("auto_ranks:save", &[], "b2"),
        panel_press("auto_ranks:confirm", &[], "b3"),
    ];
    let confirmed: Vec<Action> = (presses.into_iter())
        .flat_map(|press| guild.core.handle(press, at))
        .collect();
    assert!(
        (confirmed.iter()).any(|action| matches!(action, Action::Save(Part::RankRules(_)))),
        "{confirmed:?}"
    );
    guild.first = at;
    confirmed
}

fn elite_in_the_top(place: u32) -> Vec<RankRule> {
    vec![
        rule("Member", None, None, None),
        placed("Elite", place),
        placed("Officer", 100),
    ]
}

#[test]
fn a_stricter_rule_starts_the_period_again() {
    let mut guild = Guild::new(elite_in_the_top(5_000));
    guild.run(0, &carl_at(Place(5_431)));
    let confirmed = elite_asks_for(&mut guild, &["off", "off", "off", "1000"]);
    assert_eq!(graces(&confirmed), none());
    let ran = guild.run_on(guild.first, confirmed, &[]);
    let again = GracePeriod {
        place: 1_000,
        ..carls_grace(43_202 + 604_800, None)
    };
    assert_eq!(graces(&ran), written(again));
    assert_eq!(promotions(&ran), Vec::<&str>::new());
}

#[test]
fn a_wider_rule_keeps_the_period_of_a_member_who_still_misses_it() {
    let mut guild = Guild::new(elite_in_the_top(1_000));
    guild.run(0, &carl_at(Place(5_431)));
    let confirmed = elite_asks_for(&mut guild, &["off", "off", "off", "5000"]);
    let ran = guild.run_on(guild.first, confirmed, &[]);
    assert_eq!(graces(&ran), written(carls_grace(WEEK_LATER, None)));
}

#[test]
fn a_rule_without_its_place_ends_the_period_at_once() {
    let mut guild = Guild::new(elite_in_the_top(5_000));
    guild.run(0, &carl_at(Place(5_431)));
    let confirmed = elite_asks_for(&mut guild, &["off", "1", "off", "off"]);
    assert_eq!(graces(&confirmed), ended(CARL));
}

fn press(guild: &mut Guild, area: &str, control: &str) -> Vec<Action> {
    let open = format!("open:{area}");
    let open = member_press(&open, &[], &[ADMIN_ROLE], false, "t1");
    guild.core.handle(open, guild.now);
    guild
        .core
        .handle(panel_press(control, &[], "b1"), guild.now)
}

const EVERYBODY: [(PlayerUuid, &str); 4] = [
    (STEVE, "Officer"),
    (ALEX, "Member"),
    (BOB, "Member"),
    (CARL, "Elite"),
];

#[test]
fn each_switch_that_turns_off_ends_all_periods_and_on_again_adopts_the_ranks() {
    let switches = [
        ("commands", "toggle:coleweight.enabled"),
        ("auto_ranks", "toggle:auto_ranks.enabled"),
        ("auto_ranks", "toggle:auto_ranks.demote_lost_place"),
    ];
    for (area, switch) in switches {
        let mut guild = Guild::new(member_elite_officer());
        guild.run(0, &carl_at(Place(5_431)));
        // By hand, so Carl is exempt until the ranks are adopted again.
        guild.line("[MVP] Carl was promoted from Elite to Officer");
        guild.line("[MVP] Carl was demoted from Officer to Elite");
        assert_eq!(
            graces(&guild.run(1, &[(CARL, Place(5_431)), (STEVE, Hidden)])).len(),
            1
        );
        let off = press(&mut guild, area, switch);
        assert_eq!(graces(&off), ended(STEVE), "{switch}");
        assert!(
            off.contains(&Action::Save(Part::RanksAdopted(false))),
            "{switch}"
        );
        let [(written, removed)] = &given(&off)[..] else {
            panic!("{switch}: {off:?}");
        };
        assert!(written.is_empty(), "{switch}");
        assert_eq!(removed, &[STEVE, ALEX, BOB], "{switch}");
        // With Coleweight on again, nothing else changed the ranks.
        let mut on = press(&mut guild, area, switch);
        if switch.ends_with("demote_lost_place") {
            on = guild
                .core
                .handle(panel_press("auto_ranks:confirm", &[], "b2"), guild.now);
        }
        assert!(
            on.contains(&Action::Save(Part::RanksAdopted(true))),
            "{switch}: {on:?}"
        );
        let everybody = EVERYBODY.map(|(uuid, rank)| GivenRank {
            uuid,
            rank: rank.into(),
        });
        assert_eq!(given(&on), [(everybody.to_vec(), vec![])], "{switch}");
    }
}

// The variables can turn the switch on, so no preview comes before it.
#[test]
fn the_first_member_list_adopts_the_ranks_as_they_are() {
    let (settings, kept) = demoting(member_elite_officer());
    let mut guild = Guild::with((settings, kept), "Officer", "Elite");
    let listed = guild.started();
    let everybody = EVERYBODY.map(|(uuid, rank)| GivenRank {
        uuid,
        rank: rank.into(),
    });
    assert_eq!(given(&listed), [(everybody.to_vec(), vec![])]);
    assert!(listed.contains(&Action::Save(Part::RanksAdopted(true))));
}

// The reads have no fixed order. After three of the four, the run knows that Steve or Carl still
// misses the place, a week after the first run.
#[test]
fn coleweight_that_turns_off_during_a_run_demotes_nobody() {
    let mut guild = Guild::new(member_elite_officer());
    let both = [(CARL, Place(5_431)), (STEVE, Place(5_431))];
    guild.run(0, &both);
    let start = guild.first + DAY * 7;
    let started = guild.core.handle(Event::Tick, start);
    let list = list_with("Officer", "Elite");
    let (mut at, mut actions) = read_list(&mut guild.core, started, start, list);
    let mut read = 0;
    while read < 3 {
        actions = match asked(&actions)[..] {
            [Fetch::Coleweight(uuid)] => {
                read += 1;
                guild.core.handle(answer(uuid, &both), at)
            }
            _ => {
                at += Duration::from_secs(1);
                guild.core.handle(Event::Tick, at)
            }
        };
    }
    guild.now = at;
    let off = press(&mut guild, "commands", "toggle:coleweight.enabled");
    let sent = sends_over_time(&mut guild.core, off, at);
    assert_eq!(promotions(&sent), Vec::<&str>::new());
}

// The round starts 2 seconds after the first run here, and the new rules start a second run half a
// day later, which still takes its places.
#[test]
fn one_read_that_two_runs_take_counts_as_one_good_run() {
    let (settings, kept) = demoting(member_elite_officer());
    let elite = GivenRank {
        uuid: CARL,
        rank: "Elite".into(),
    };
    let kept = Kept {
        ranks_adopted: true,
        given_ranks: vec![elite],
        grace_periods: vec![carls_grace(WEEK_LATER, None)],
        coleweight: ColeweightHistory {
            last_round: Some(wall(4) - DAY),
            ..ColeweightHistory::default()
        },
        ..kept
    };
    let settings = settings.with_coleweight_leaderboards(true);
    let mut guild = Guild::with((settings, kept), "Officer", "Elite");
    let costs = || vec![Action::Fetch(Fetch::ColeweightCosts)];
    let place = |uuid| answer(uuid, &[]);
    let started = guild.started();
    let list = list_with("Officer", "Elite");
    let (later, mut first) = read_list(&mut guild.core, started, guild.now, list);
    first.extend(round(&mut guild.core, costs(), later, place).actions);
    let once = carls_grace(WEEK_LATER, Some(4));
    assert_eq!(graces(&first), written(once));

    let confirmed = elite_asks_for(&mut guild, &["off", "1", "off", "5000"]);
    let second = guild.run_on(guild.first, confirmed, &[]);
    let run = Action::Save(Part::LastRankRun(Some(wall(43_202))));
    assert!(second.contains(&run), "{second:?}");
    assert_eq!(asked(&second), []);
    assert_eq!(graces(&second), none());

    let next_round = guild.first + HALF_A_DAY + Duration::from_secs(2);
    let started = guild.core.handle(Event::Tick, next_round);
    round(&mut guild.core, started, next_round, place);
    let third = guild.run(1, &[]);
    assert_eq!(asked(&third), []);
    assert_eq!(graces(&third), ended(CARL));
}
