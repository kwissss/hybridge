// Any sequence of links, guild changes, settings, failures, and restarts leaves each member with
// the roles that they should have. `mise run role-sequences` runs many more cases.
use std::collections::{BTreeMap, BTreeSet};

use proptest::prelude::*;
use proptest::strategy::Union;
use proptest::test_runner::FileFailurePersistence;

use super::player_links::link;
use super::role_steps::{Change, HIGHEST, MEMBERS, NEW_VERIFIED, Place, Saved, Step, SyncedRoles};
use super::role_world::World;
use super::roles::{EVENTS, JOIN, MEMBER, PLAIN, VERIFIED, role};
use super::*;

#[derive(Debug, Clone, Copy)]
struct Kind {
    failures: bool,
    restarts: bool,
    settings: bool,
}

#[derive(Debug, Clone)]
struct Case {
    roles: SyncedRoles,
    saved: Saved,
    has: BTreeMap<u64, BTreeSet<u64>>,
    alex: Place,
    steps: Vec<Step>,
}

fn some_roles() -> impl Strategy<Value = Vec<u64>> {
    prop::sample::subsequence(
        vec![VERIFIED, MEMBER, PLAIN, EVENTS, JOIN, NEW_VERIFIED],
        0..=6,
    )
}

fn place() -> impl Strategy<Value = Place> {
    prop::sample::select(vec![Place::Outside, Place::Member, Place::Officer])
}

fn change() -> impl Strategy<Value = Change> {
    let one = 0..MEMBERS.len();
    prop_oneof![
        (one.clone(), one.clone()).prop_map(|(member, player)| Change::Link { member, player }),
        one.clone().prop_map(|member| Change::Unlink { member }),
        (one, any::<bool>()).prop_map(|(player, leaves)| Change::Guild { player, leaves }),
    ]
}

fn step(kind: Kind) -> impl Strategy<Value = Step> {
    // Each role fails one time in eight, and half of the failures are refusals.
    let answer = any::<[u8; 4]>().prop_map(move |[a, b, c, d]| {
        let failed = if kind.failures { a & b & c } else { 0 };
        Step::Answer {
            failed,
            refused: failed & d,
        }
    });
    let verified = prop::sample::select(vec![
        Some(VERIFIED),
        Some(NEW_VERIFIED),
        Some(JOIN),
        Some(PLAIN),
        None,
    ]);
    let guild = prop::sample::select(vec![vec![MEMBER], vec![EVENTS], vec![MEMBER, JOIN], vec![]]);
    let access = (any::<bool>(), prop::sample::select(vec![HIGHEST, 45, 65]));
    let mut steps = vec![
        (6, answer.boxed()),
        (4, change().prop_map(Step::Change).boxed()),
        (
            2,
            access
                .prop_map(|(manage_roles, top)| Step::Access { manage_roles, top })
                .boxed(),
        ),
        (
            2,
            [prop::option::of(place()), prop::option::of(place())]
                .prop_map(Step::Relist)
                .boxed(),
        ),
        (1, Just(Step::FirstList).boxed()),
        (
            1,
            (0..MEMBERS.len(), any::<bool>())
                .prop_map(|(member, seen)| Step::Server { member, seen })
                .boxed(),
        ),
    ];
    if kind.settings {
        steps.extend([
            (1, verified.prop_map(Step::Verified).boxed()),
            (1, guild.prop_map(Step::GuildRoles).boxed()),
            (1, some_roles().prop_map(Step::JoinRoles).boxed()),
            (1, Just(Step::Stop).boxed()),
        ]);
    }
    if kind.restarts {
        let crash = (change(), 0..8usize).prop_map(|(change, after)| Step::Crash(change, after));
        steps.extend([(1, Just(Step::Restart).boxed()), (1, crash.boxed())]);
    }
    Union::new_weighted(steps)
}

// Rows that the database of an older version can hold, with the roles that the members then have.
fn saved(join: Vec<u64>) -> impl Strategy<Value = (Saved, BTreeMap<u64, BTreeSet<u64>>)> {
    let links = prop::sample::select(vec![
        vec![],
        vec![link(7, "Steve")],
        vec![link(7, "Alex")],
        vec![link(7, "Steve"), link(8, "Alex")],
    ]);
    let by = prop::option::of(prop::sample::select(vec![STEVE, ALEX]));
    let waiting = prop::collection::vec((0..MEMBERS.len(), some_roles(), by), 0..4);
    let given = prop::collection::vec(any::<bool>(), 12);
    (links, waiting, given).prop_map(move |(links, waiting, given)| {
        let mut has: BTreeMap<u64, BTreeSet<u64>> = BTreeMap::new();
        let pairs = (links.iter()).flat_map(|link| join.iter().map(move |&id| (link, id)));
        let given: Vec<_> = (pairs.zip(given))
            .filter(|(_, given)| *given)
            .map(|((link, id), _)| {
                has.entry(link.discord.get()).or_default().insert(id);
                (link.uuid, role(id))
            })
            .collect();
        let members = (waiting.into_iter())
            .filter(|(_, roles, _)| !roles.is_empty())
            .map(|(member, roles, by)| {
                has.entry(MEMBERS[member]).or_default().extend(&roles);
                let roles = roles.into_iter().map(role).collect();
                (role(MEMBERS[member]), roles, by)
            })
            .collect();
        let waiting = WaitingRemovals {
            dropped: Vec::new(),
            members,
        };
        let saved = Saved {
            links,
            given,
            waiting,
        };
        (saved, has)
    })
}

fn case(kind: Kind) -> impl Strategy<Value = Case> {
    let fresh = Saved {
        links: vec![link(7, "Steve")],
        ..Saved::default()
    };
    (some_roles(), any::<bool>()).prop_flat_map(move |(join, ranks)| {
        let start = prop_oneof![Just((fresh.clone(), BTreeMap::new())), saved(join.clone())];
        let alex = prop::sample::select(vec![Place::Outside, Place::Member]);
        let steps = prop::collection::vec(step(kind), 1..30);
        (start, alex, steps).prop_map(move |((saved, has), alex, steps)| Case {
            roles: SyncedRoles {
                verified: Some(VERIFIED),
                guild: vec![MEMBER],
                join: join.clone(),
                ranks,
            },
            saved,
            has,
            alex,
            steps,
        })
    })
}

fn run(kind: Kind, case: Case) -> Result<(), String> {
    let places = [Place::Officer, case.alex];
    let mut world = World::new(case.roles, case.saved, case.has, places);
    for step in case.steps {
        world.step(step)?;
    }
    world.settle()?;
    world.silent_refusal()?;
    world.all_on_server();
    world.first_list();
    // The second move of the bot's role ends each refusal.
    for top in [HIGHEST, HIGHEST + 1] {
        world.step(Step::Access {
            manage_roles: true,
            top,
        })?;
    }
    world.settle()?;
    world.next_list();
    world.settle()?;
    if !kind.failures && !world.stopped {
        world.wrong_role(true)?;
    }
    world.restart();
    world.first_list();
    world.settle()?;
    world.wrong_role(false)?;
    world.role_taken_twice()
}

fn cases() -> u32 {
    std::env::var("ROLE_SEQUENCES").map_or(48, |cases| cases.parse().expect("a number of cases"))
}

fn check(kind: Kind) {
    let mut runner = proptest::test_runner::TestRunner::new(ProptestConfig {
        cases: cases(),
        max_shrink_iters: 10_000,
        source_file: Some(file!()),
        ..ProptestConfig::with_failure_persistence(FileFailurePersistence::WithSource(
            "proptest-regressions",
        ))
    });
    let ran = runner.run(&case(kind), |case| {
        run(kind, case).map_err(TestCaseError::fail)
    });
    if let Err(failure) = ran {
        panic!("{failure}");
    }
}

#[test]
fn links_and_guild_changes_end_with_the_right_roles() {
    check(Kind {
        failures: false,
        restarts: false,
        settings: false,
    });
}

#[test]
fn settings_and_restarts_end_with_the_right_roles() {
    check(Kind {
        failures: false,
        restarts: true,
        settings: true,
    });
}

#[test]
fn failed_changes_end_with_the_right_roles() {
    check(Kind {
        failures: true,
        restarts: false,
        settings: true,
    });
}

#[test]
fn failed_changes_and_restarts_end_with_the_right_roles() {
    check(Kind {
        failures: true,
        restarts: true,
        settings: true,
    });
}
