// The member list shows the old name of a member who renamed until their next login. Mojang gives
// that name to nobody.
use super::auto_rank_runs::{logged_in_with, on, only_alex_has_the_days, read_list};
use super::auto_ranks::{MOJANG_DAVE, joined_days_ago, rule};
use super::coleweight_ranks::{answer_reads, member_elite_officer, promotions};
use super::daily_run_requests::run_times;
use super::game_lines::GUILD_MASTER;
use super::guild_key_refusals::alerts;
use super::members_page::{fetches, list_of, listed};
use super::rank_demotions::given;
use super::rank_graces::Read::Place;
use super::rank_graces::{DAY, Read, WEEK_LATER, answer, carl_at, carls_grace, demoting, graces};
use super::*;

const NOBODY: [&str; 0] = [];

fn days_for_elite() -> Vec<RankRule> {
    vec![
        rule("Member", None, None, None),
        rule("Elite", None, Some(200), None),
    ]
}

// Steve is an officer, and these are the other members.
fn guild_list(elite: &[&str], members: &[&str]) -> Vec<Event> {
    let row = |names: &[&str]| {
        let shown: String = names.iter().map(|name| format!("{name} ●  ")).collect();
        listed(&shown, &vec![false; names.len()])
    };
    list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line("                             -- Officer --"),
        row(&["Steve"]),
        line("                             -- Elite --"),
        row(elite),
        line("                             -- Member --"),
        row(members),
    ])
}

fn members_with(names: &[&str]) -> Vec<Event> {
    guild_list(&["Carl"], &[&["Alex", "Bob"], names].concat())
}

// Mojang knows Dave, and the lookup of Zed fails. No player has another name of the lists.
fn names_answered(core: &mut Core, mut actions: Vec<Action>, now: Instant) -> Vec<Action> {
    let answers: Vec<Event> = (fetches(&actions).into_iter())
        .filter_map(|fetch| match fetch {
            Fetch::UuidOfName(name) if name == "dave" => Some(fetched(fetch.clone(), MOJANG_DAVE)),
            Fetch::UuidOfName(name) if name == "zed" => {
                Some(fetched_with_limit(fetch.clone(), 500, "", None))
            }
            Fetch::UuidOfName(name) => Some(no_player(name)),
            Fetch::UuidsOfNames(_) => Some(fetched(fetch.clone(), "[]")),
            _ => None,
        })
        .collect();
    for answer in answers {
        actions.extend(core.handle(answer, now));
    }
    actions
}

struct Runs {
    core: Core,
    first: Instant,
    started: Vec<Action>,
    // Carl lost his place at the start.
    reads: Vec<(PlayerUuid, Read)>,
}

impl Runs {
    fn new(start: (Settings, Kept), login_list: Vec<Event>) -> Self {
        let (mut core, now, started) = logged_in_with(start, &GUILD_MASTER, login_list);
        let started = names_answered(&mut core, started, now);
        Self {
            core,
            first: now - Duration::from_secs(2),
            started,
            reads: carl_at(Place(5_431)).into(),
        }
    }

    // The run of this day, from 0, with every action of it.
    fn run(&mut self, day: u32, list: Vec<Event>) -> Vec<Action> {
        // The login came 2 seconds after the first of these times.
        let start = (self.first + DAY * day).max(self.first + Duration::from_secs(2));
        let mut started = std::mem::take(&mut self.started);
        started.extend(self.core.handle(Event::Tick, start));
        let (mut saved, started): (Vec<Action>, _) =
            (started.into_iter()).partition(|action| matches!(action, Action::Save(_)));
        let (later, listed) = read_list(&mut self.core, started, start, list);
        let named = names_answered(&mut self.core, listed, later);
        let reads = &self.reads;
        let (_, _, ran) = answer_reads(&mut self.core, named, later, |uuid| answer(uuid, reads));
        saved.extend(ran);
        saved
    }
}

fn left_out(text: &str) -> Action {
    alert(AlertKind::AutoRanksLeftOut, text, YELLOW)
}

#[test]
fn a_run_leaves_out_the_old_name_with_one_alert_and_promotes_the_others() {
    let mut runs = Runs::new(only_alex_has_the_days(days_for_elite()), members_with(&[]));
    let ran = runs.run(0, members_with(&["Old_Dave"]));
    assert_eq!(promotions(&ran), ["Alex Elite"]);
    assert_eq!(
        alerts(&ran),
        [&left_out(
            "Automatic ranks left out Old\\_Dave, because no player has that name. Hypixel shows a \
             new name after the member's next login."
        )]
    );
    let next = runs.run(1, members_with(&["Old_Dave"]));
    assert_eq!(alerts(&next), Vec::<&Action>::new());
}

#[test]
fn a_run_with_several_new_old_names_sends_one_alert_that_names_only_them() {
    let mut runs = Runs::new(on(days_for_elite()), members_with(&[]));
    runs.run(0, members_with(&["OldDave"]));
    let ran = runs.run(1, members_with(&["OldDave", "OldFrank", "OldErin"]));
    assert_eq!(
        alerts(&ran),
        [&left_out(
            "Automatic ranks left out OldErin and OldFrank, because no player has those names. \
             Hypixel shows a new name after each member's next login."
        )]
    );
}

#[test]
fn a_name_that_a_run_left_out_again_after_a_run_without_it_brings_a_new_alert() {
    let mut runs = Runs::new(on(days_for_elite()), members_with(&[]));
    for (day, names, sent) in [(0, &["OldDave"][..], 1), (1, &[], 0), (2, &["OldDave"], 1)] {
        let ran = runs.run(day, members_with(names));
        let kinds = (alerts(&ran).into_iter())
            .filter(|action| {
                matches!(action, Action::Alert { kind, .. } if *kind == AlertKind::AutoRanksLeftOut)
            })
            .count();
        assert_eq!(kinds, sent, "{day}");
    }
}

#[test]
fn a_failed_lookup_beside_an_old_name_still_skips_the_run() {
    let mut runs = Runs::new(only_alex_has_the_days(days_for_elite()), members_with(&[]));
    // Mojang takes ten names in one request, so Zed's lookup can fail alone.
    let old = "Old1 Old2 Old3 Old4 Old5 Old6 Old7 Old8 Old9 Old10";
    let names: Vec<&str> = old.split(' ').chain(["Zed"]).collect();
    let ran = runs.run(0, members_with(&names));
    assert_eq!(promotions(&ran), NOBODY);
    let skipped = alert(
        AlertKind::AutoRanksSkipped,
        "Automatic ranks skipped this run. Hybridge couldn't look up every member. It tries again \
         in an hour.",
        YELLOW,
    );
    assert_eq!(alerts(&ran), [&skipped]);
}

#[test]
fn an_old_name_under_a_rank_without_a_rule_brings_no_alert() {
    let rules = vec![
        rule("Elite", None, None, None),
        rule("Officer", None, Some(200), None),
    ];
    let mut runs = Runs::new(on(rules), members_with(&[]));
    let ran = runs.run(0, members_with(&["OldDave"]));
    assert_eq!(promotions(&ran), ["Carl Officer"]);
    assert_eq!(alerts(&ran), Vec::<&Action>::new());
}

#[test]
fn the_run_after_one_that_left_a_member_out_comes_a_day_later() {
    let mut runs = Runs::new(on(days_for_elite()), members_with(&[]));
    let ran = runs.run(0, members_with(&["OldDave"]));
    assert_eq!(run_times(&ran), [Some(wall(2))]);
    let day = runs.first + DAY;
    let early = runs.core.handle(Event::Tick, day - Duration::from_secs(1));
    assert_eq!(run_times(&early), []);
    let next = runs.core.handle(Event::Tick, day);
    assert_eq!(run_times(&next), [Some(wall(86_402))]);
}

#[test]
fn the_left_out_member_is_promoted_once_the_list_has_their_new_name() {
    let (settings, kept) = on(days_for_elite());
    let join_dates = joined_days_ago(&[(DAVE, 231)]);
    let mut runs = Runs::new(
        (settings, Kept { join_dates, ..kept }),
        members_with(&["OldDave"]),
    );
    let ran = runs.run(0, members_with(&["OldDave"]));
    assert_eq!(promotions(&ran), NOBODY);
    let next = runs.run(1, members_with(&["Dave"]));
    assert_eq!(promotions(&next), ["Dave Elite"]);
}

// Carl lost his place a week before, and the ranks were adopted then.
#[test]
fn a_run_that_demotes_a_member_never_moves_the_left_out_one() {
    for elite in [&["Carl"][..], &["Carl", "OldDave"]] {
        let list = || guild_list(elite, &["Alex", "Bob"]);
        let (settings, kept) = demoting(member_elite_officer());
        let ranks = [(STEVE, "Officer"), (CARL, "Elite"), (DAVE, "Elite")];
        let given_ranks = ranks.map(|(uuid, rank)| GivenRank {
            uuid,
            rank: rank.into(),
        });
        let kept = Kept {
            ranks_adopted: true,
            given_ranks: given_ranks.into(),
            grace_periods: vec![carls_grace(0, None)],
            ..kept
        };
        let mut runs = Runs::new((settings, kept), list());
        let ran = runs.run(0, list());
        assert_eq!(promotions(&ran), ["Carl Member"], "{elite:?}");
        assert_eq!(graces(&ran), [], "{elite:?}");
    }
}

#[test]
fn the_ranks_are_adopted_without_the_member_of_an_old_name() {
    let list = |name| guild_list(&["Carl", name], &["Alex", "Bob"]);
    let start = || demoting(member_elite_officer());
    let adopted = |actions: &[Action]| actions.contains(&Action::Save(Part::RanksAdopted(true)));
    // A failed lookup still makes the adoption wait.
    let mut runs = Runs::new(start(), list("Zed"));
    assert!(!adopted(&runs.run(0, list("Zed"))));

    let mut runs = Runs::new(start(), list("OldDave"));
    let ran = runs.run(0, list("OldDave"));
    assert!(adopted(&ran), "{ran:?}");
    let others = [
        (STEVE, "Officer"),
        (ALEX, "Member"),
        (BOB, "Member"),
        (CARL, "Elite"),
    ];
    let others = others.map(|(uuid, rank)| GivenRank {
        uuid,
        rank: rank.into(),
    });
    assert_eq!(given(&ran), [(others.to_vec(), vec![])]);
    let carl = carls_grace(WEEK_LATER, None);
    assert_eq!(graces(&ran), [(vec![carl], vec![])]);

    // Dave gets no grace period before a run saw him hold his place.
    for (day, place, dave_until) in [
        (1, 5_001, None),
        (2, 5_000, None),
        (3, 5_001, Some(3 * 86_400 + WEEK_LATER)),
    ] {
        runs.reads = vec![(CARL, Place(5_431)), (DAVE, Place(place))];
        let ran = runs.run(day, list("Dave"));
        let expected = dave_until.map(|until| {
            let dave = GracePeriod {
                uuid: DAVE,
                ..carls_grace(until, None)
            };
            (vec![dave], vec![])
        });
        assert_eq!(graces(&ran), Vec::from_iter(expected), "{day}");
    }
}
