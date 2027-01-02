use super::auto_rank_runs::{logged_in, on, read};
use super::auto_ranks::{MOJANG_DAVE, list_with_dave, members};
use super::coleweight::{
    GOOD, asked, at_place, changed, coleweight, coleweight_on, hidden, throttled,
};
use super::coleweight_ranks::{answer_reads, member_elite_officer, promotions, with_coleweight};
use super::coleweight_top::in_game;
use super::fun::steve_types;
use super::lookups::answered;
use super::members_page::feed;
use super::panel::{member_press, panel_press};
use super::*;

const DAY: Duration = Duration::from_secs(86_400);
// Everyone in the list of auto_ranks.rs but the bridge account, in the order of the UUIDs.
pub(super) const MEMBERS: [PlayerUuid; 4] = [STEVE, ALEX, BOB, CARL];

// Recorded on 2026-12-26 from ninjune.dev's /api/cwinfo, which gives some costs as text.
pub(super) const COSTS: &str = include_str!("fixtures/coleweight_costs.json");

pub(super) fn leaderboards_on() -> Settings {
    coleweight_on().with_coleweight_leaderboards(true)
}

pub(super) fn costs(body: &str) -> Event {
    fetched(Fetch::ColeweightCosts, body)
}

pub(super) fn weighs(uuid: PlayerUuid, weight: f64, profile: &str) -> Event {
    let body = changed(|body| {
        body["coleweight"] = weight.into();
        body["profile"] = profile.into();
    });
    fetched(coleweight(uuid), &body)
}

// The answers for members on the profile Apple. The SkyBlock API of everyone else is hidden.
pub(super) fn weights(rows: &[(PlayerUuid, f64)]) -> impl Fn(PlayerUuid) -> Event {
    move |uuid| match rows.iter().find(|(member, _)| *member == uuid) {
        Some((_, weight)) => weighs(uuid, *weight, "Apple"),
        None => fetched(coleweight(uuid), &hidden()),
    }
}

pub(super) struct RoundEnd {
    pub at: Instant,
    pub read: Vec<PlayerUuid>,
    pub actions: Vec<Action>,
}

// Answers a round that asked for its first cost table, up to the second one.
pub(super) fn round_with(
    core: &mut Core,
    mut actions: Vec<Action>,
    now: Instant,
    [before, after]: [Event; 2],
    answer: impl Fn(PlayerUuid) -> Event,
) -> RoundEnd {
    let (mut at, mut read, mut all) = (now, Vec::new(), Vec::new());
    let (mut before, mut after) = (Some(before), Some(after));
    loop {
        let reads = asked(&actions);
        all.append(&mut actions);
        actions = match reads[..] {
            [Fetch::ColeweightCosts] => {
                let table = before.take().or_else(|| after.take());
                core.handle(table.expect("two cost tables"), at)
            }
            [Fetch::Coleweight(uuid)] => {
                read.push(uuid);
                core.handle(answer(uuid), at)
            }
            [] => panic!("the round asks for nothing"),
            _ => panic!("one read at a time: {reads:?}"),
        };
        if after.is_none() {
            all.append(&mut actions);
            read.sort();
            return RoundEnd {
                at,
                read,
                actions: all,
            };
        }
        for _ in 0..2 {
            if asked(&actions).is_empty() {
                at += Duration::from_secs(1);
                actions.extend(core.handle(Event::Tick, at));
            }
        }
    }
}

pub(super) fn round(
    core: &mut Core,
    actions: Vec<Action>,
    now: Instant,
    answer: impl Fn(PlayerUuid) -> Event,
) -> RoundEnd {
    round_with(core, actions, now, [costs(COSTS), costs(COSTS)], answer)
}

#[test]
fn a_round_reads_the_cost_table_then_each_member_and_the_cost_table_again() {
    let (mut core, now, started) = logged_in((leaderboards_on(), members(vec![])));
    assert_eq!(asked(&started), [Fetch::ColeweightCosts]);
    let end = round(&mut core, started, now, |uuid| {
        fetched(coleweight(uuid), GOOD)
    });
    assert_eq!(end.read, MEMBERS);
    let asks = asked(&end.actions);
    assert_eq!(asks.first(), Some(&Fetch::ColeweightCosts));
    assert_eq!(asks.last(), Some(&Fetch::ColeweightCosts));
    assert_eq!(asks.len(), 6);
    // The next round comes a day after this one started.
    let start = now - Duration::from_secs(2);
    let early = core.handle(Event::Tick, start + DAY - Duration::from_secs(1));
    assert_eq!(asked(&early), []);
    let next = core.handle(Event::Tick, start + DAY);
    assert_eq!(asked(&next), [Fetch::ColeweightCosts]);
}

#[test]
fn nobody_is_read_while_the_leaderboards_or_coleweight_are_off() {
    let off = [
        settings().with_coleweight_leaderboards(true),
        coleweight_on(),
        coleweight_on().with_coleweight_leaderboards(false),
    ];
    for settings in off {
        let (mut core, now, started) = logged_in((settings, members(vec![])));
        assert_eq!(asked(&started), []);
        assert_eq!(asked(&core.handle(Event::Tick, now + DAY * 2)), []);
    }
}

fn asks_costs() -> Vec<Action> {
    vec![Action::Fetch(Fetch::ColeweightCosts)]
}

// Automatic ranks and the leaderboards are on.
pub(super) fn both_on() -> (Settings, Kept) {
    let (settings, kept) = with_coleweight(on(member_elite_officer()));
    (settings.with_coleweight_leaderboards(true), kept)
}

pub(super) fn placed_alex(uuid: PlayerUuid) -> Event {
    let place = if uuid == ALEX { 5_000 } else { 17_745 };
    fetched(coleweight(uuid), &at_place(place))
}

#[test]
fn automatic_ranks_take_the_places_of_the_round_so_each_member_is_read_once_a_day() {
    let (mut core, now, mut started) = logged_in(both_on());
    let start = now - Duration::from_secs(2);
    for day in 1..=2 {
        assert_eq!(asked(&started), [Fetch::ColeweightCosts], "day {day}");
        let from = if day == 1 { now } else { start + DAY };
        let (later, listed) = read(&mut core, started, from);
        assert_eq!(asked(&listed), []);
        let end = round(&mut core, asks_costs(), later, placed_alex);
        assert_eq!(end.read, MEMBERS, "day {day}");
        assert_eq!(promotions(&end.actions), ["Alex Elite"], "day {day}");
        let mut after = Vec::new();
        for minute in 0..60 {
            let at = end.at + Duration::from_secs(60 * minute);
            after.extend(core.handle(Event::Tick, at));
        }
        assert_eq!(asked(&after), [], "day {day}");
        started = core.handle(Event::Tick, start + DAY);
    }
}

#[test]
fn a_run_at_another_time_of_the_day_reads_nobody_again() {
    let (settings, kept) = both_on();
    let kept = Kept {
        // The run is due 5 hours after the round.
        last_rank_run: Some(wall(2) - Duration::from_secs(19 * 3_600)),
        ..kept
    };
    let (mut core, now, started) = logged_in((settings, kept));
    round(&mut core, started, now, placed_alex);
    let due = now + Duration::from_secs(5 * 3_600);
    let run = core.handle(Event::Tick, due);
    let (later, listed) = read(&mut core, run, due);
    assert_eq!(asked(&listed), []);
    let sent = sends_over_time(&mut core, listed, later);
    assert_eq!(promotions(&sent), ["Alex Elite"]);
}

#[test]
fn a_member_whose_read_failed_in_the_round_is_not_read_again_by_the_run() {
    let (mut core, now, started) = logged_in(both_on());
    let (later, _) = read(&mut core, started, now);
    let end = round(&mut core, asks_costs(), later, |uuid| match uuid {
        ALEX => super::lookups::answered(coleweight(ALEX), 502, GOOD),
        uuid => fetched(coleweight(uuid), GOOD),
    });
    assert_eq!(end.read, MEMBERS);
    assert_eq!(promotions(&end.actions), Vec::<&str>::new());
    assert!(end.actions.iter().any(|action| matches!(
        action,
        Action::Alert {
            kind: AlertKind::AutoRanksUnchecked,
            ..
        }
    )));
}

#[test]
fn turning_the_leaderboards_off_ends_the_round_and_the_run_reads_the_rest() {
    let (mut core, now, started) = logged_in(both_on());
    let (later, _) = read(&mut core, started, now);
    let first = core.handle(costs(COSTS), later);
    let [Fetch::Coleweight(uuid)] = asked(&first)[..] else {
        panic!("{first:?}");
    };
    let open = member_press("open:commands", &[], &[ADMIN_ROLE], false, "t9");
    core.handle(open, later);
    core.handle(
        panel_press("toggle:coleweight.leaderboards", &[], "b9"),
        later,
    );
    let actions = core.handle(placed_alex(uuid), later);
    let (_, rest, _) = answer_reads(&mut core, actions, later, placed_alex);
    assert_eq!(rest.len(), 3);
    assert!(!rest.contains(&uuid));
    let tomorrow = core.handle(Event::Tick, now + DAY * 2);
    assert_eq!(asked(&tomorrow), []);
}

#[test]
fn a_round_reads_a_member_again_whose_answer_is_older_than_its_cost_table() {
    let (mut core, now, started) = logged_in((leaderboards_on(), members(vec![])));
    let shown = core.handle(steve_types("!cw"), now);
    assert_eq!(asked(&shown), [coleweight(STEVE)]);
    core.handle(fetched(coleweight(STEVE), GOOD), now);
    let end = round(&mut core, started, now, placed_alex);
    assert_eq!(end.read, MEMBERS);
}

// A round waits 5 minutes for the throttles of ninjune.dev, as the run does.
#[test]
fn a_long_throttle_ends_the_round_and_the_next_one_comes_a_day_later() {
    let (mut core, now, _) = logged_in((leaderboards_on(), members(vec![])));
    let first = core.handle(costs(COSTS), now);
    let [Fetch::Coleweight(uuid)] = asked(&first)[..] else {
        panic!("{first:?}");
    };
    let hour = Duration::from_secs(3_600);
    core.handle(throttled(uuid, Some(hour)), now);
    let mut after = Vec::new();
    for minute in 1..=180 {
        let at = now + Duration::from_secs(60 * minute);
        after.extend(core.handle(Event::Tick, at));
    }
    assert_eq!(asked(&after), []);
    let next = core.handle(Event::Tick, now + DAY);
    round(&mut core, next, now + DAY, placed_alex);
    assert_eq!(
        in_game(&mut core, "!cw top", now + DAY + hour),
        "Top coleweight, #1 Alex 727.59, #1 Bob 727.59, #1 Carl 727.59, #1 Steve 727.59"
    );
}

#[test]
fn a_short_throttle_holds_the_round_until_it_ends() {
    let (mut core, now, _) = logged_in((leaderboards_on(), members(vec![])));
    let first = core.handle(costs(COSTS), now);
    let [Fetch::Coleweight(uuid)] = asked(&first)[..] else {
        panic!("{first:?}");
    };
    core.handle(throttled(uuid, Some(Duration::from_secs(90))), now);
    let ends = now + Duration::from_secs(90);
    let mut reads = Vec::new();
    for second in 0..60 {
        let at = ends + Duration::from_secs(second);
        let mut asks = asked(&core.handle(Event::Tick, at));
        while let Some(fetch) = asks.pop() {
            if let Fetch::Coleweight(uuid) = fetch {
                asks = asked(&core.handle(placed_alex(uuid), at));
            }
            reads.push(fetch);
        }
    }
    assert_eq!(reads.len(), 4);
    assert!(!reads.contains(&coleweight(uuid)));
    assert_eq!(reads[3], Fetch::ColeweightCosts);
}

#[test]
fn a_round_that_is_due_during_a_throttle_starts_once_it_ends() {
    let (mut core, now, started) = logged_in((leaderboards_on(), members(vec![])));
    round(&mut core, started, now, placed_alex);
    let due = now + DAY;
    let typed = due - Duration::from_secs(60);
    let shown = core.handle(steve_types("!cw"), typed);
    assert_eq!(asked(&shown), [coleweight(STEVE)]);
    core.handle(throttled(STEVE, Some(Duration::from_secs(90))), typed);
    for second in 0..30 {
        let held = core.handle(Event::Tick, due + Duration::from_secs(second));
        assert_eq!(asked(&held), [], "second {second}");
    }
    let next = core.handle(Event::Tick, due + Duration::from_secs(30));
    assert_eq!(asked(&next), [Fetch::ColeweightCosts]);
}

// Answers each read as it comes, for a minute, and gives what the round asked for.
fn asked_in_a_minute(core: &mut Core, mut asks: Vec<Fetch>, from: Instant) -> Vec<Fetch> {
    let mut all = Vec::new();
    for second in 0..60 {
        let at = from + Duration::from_secs(second);
        asks.extend(asked(&core.handle(Event::Tick, at)));
        while let Some(fetch) = asks.pop() {
            if let Fetch::Coleweight(uuid) = fetch {
                asks.extend(asked(&core.handle(fetched(coleweight(uuid), GOOD), at)));
            }
            all.push(fetch);
        }
    }
    all
}

#[test]
fn a_round_waits_for_the_names_of_a_list_that_comes_meanwhile() {
    let name = Fetch::UuidOfName("dave".into());
    let dave = coleweight(DAVE);
    let answers = [
        (
            fetched(name.clone(), MOJANG_DAVE),
            vec![dave, Fetch::ColeweightCosts],
        ),
        (answered(name, 502, ""), vec![Fetch::ColeweightCosts]),
    ];
    for (answer, expected) in answers {
        let (mut core, now, started) = logged_in((leaderboards_on(), members(vec![])));
        round(&mut core, started, now, |uuid| {
            fetched(coleweight(uuid), GOOD)
        });
        // The refresh of the list, every 6 hours, falls together with the next round.
        let next = core.handle(Event::Tick, now + DAY);
        assert_eq!(asked(&next), [Fetch::ColeweightCosts]);
        let sent = sends_over_time(&mut core, next, now + DAY);
        assert!(
            sent.contains(&Action::SendInGame("g members".into())),
            "{sent:?}"
        );
        let listed = now + DAY + Duration::from_secs(6);
        let first = asked(&core.handle(costs(COSTS), listed));
        feed(&mut core, list_with_dave(), listed);
        let known = asked_in_a_minute(&mut core, first, listed);
        assert_eq!(known.len(), MEMBERS.len(), "{known:?}");
        assert!(!known.contains(&Fetch::ColeweightCosts), "{known:?}");
        let later = listed + Duration::from_secs(60);
        let named = asked(&core.handle(answer, later));
        assert_eq!(asked_in_a_minute(&mut core, named, later), expected);
    }
}

#[test]
fn a_run_that_starts_during_a_round_does_not_make_it_read_a_member_again() {
    let (settings, kept) = both_on();
    let kept = Kept {
        // The run is due 4 seconds after the round started, once two members are read.
        last_rank_run: Some(wall(6) - DAY),
        ..kept
    };
    let (mut core, now, started) = logged_in((settings, kept));
    let end = round(&mut core, started, now, |uuid| {
        super::lookups::answered(coleweight(uuid), 502, GOOD)
    });
    let started = Action::Save(Part::LastRankRun(None));
    let start = (end.actions.iter()).position(|action| *action == started);
    let (before, after) = end.actions.split_at(start.expect("a run"));
    let reads = |actions: &[Action]| {
        (asked(actions).iter())
            .filter(|fetch| matches!(fetch, Fetch::Coleweight(_)))
            .count()
    };
    assert_eq!((reads(before), reads(after)), (2, 2));
    assert_eq!(end.read, MEMBERS);
}
