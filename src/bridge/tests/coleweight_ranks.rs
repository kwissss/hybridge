use super::auto_rank_runs::{logged_in, logged_in_with, on, read, read_list};
use super::auto_ranks::rule;
use super::coleweight::{GOOD, asked, at_place, coleweight, hidden, throttled};
use super::fun::steve_types;
use super::game_lines::GUILD_MASTER;
use super::lookups::answered;
use super::name_changes::members_with_dots;
use super::panel::{member_press, panel_of, panel_press, text};
use super::*;

const DAY: Duration = Duration::from_secs(86_400);
const HOUR: Duration = Duration::from_secs(3_600);
// Alex and Bob are members, Carl is Elite, and Steve is an officer.
const ON_THE_LADDER: [PlayerUuid; 4] = [ALEX, BOB, CARL, STEVE];

pub(super) fn placed(rank: &str, place: u32) -> RankRule {
    RankRule {
        global_place: Some(place),
        ..rule(rank, None, None, None)
    }
}

pub(super) fn member_elite_officer() -> Vec<RankRule> {
    vec![
        rule("Member", None, None, None),
        placed("Elite", 5_000),
        placed("Officer", 100),
    ]
}

pub(super) fn with_coleweight((settings, kept): (Settings, Kept)) -> (Settings, Kept) {
    (settings.with_coleweight(true), kept)
}

// The daily run has the guild data and the member list, and the first member is on the way.
fn running(rules: Vec<RankRule>) -> (Core, Instant, Vec<Action>) {
    let (mut core, now, started) = logged_in(with_coleweight(on(rules)));
    assert_eq!(asked(&started), []);
    let (later, listed) = read(&mut core, started, now);
    (core, later, listed)
}

// Answers each read of the queue until none goes out for 3 seconds. Gives the players in the
// order of their reads, and every action.
pub(super) fn answer_reads(
    core: &mut Core,
    mut actions: Vec<Action>,
    now: Instant,
    answer: impl Fn(PlayerUuid) -> Event,
) -> (Instant, Vec<PlayerUuid>, Vec<Action>) {
    let (mut at, mut read, mut all) = (now, Vec::new(), Vec::new());
    loop {
        let reads = asked(&actions);
        all.extend(actions);
        actions = match reads.as_slice() {
            [Fetch::Coleweight(uuid)] => {
                read.push(*uuid);
                core.handle(answer(*uuid), at)
            }
            [] => vec![],
            more => panic!("one read at a time: {more:?}"),
        };
        if asked(&actions).is_empty() {
            for _ in 0..3 {
                at += Duration::from_secs(1);
                actions.extend(core.handle(Event::Tick, at));
                if !asked(&actions).is_empty() {
                    break;
                }
            }
        }
        if asked(&actions).is_empty() {
            all.extend(actions);
            return (at, read, all);
        }
    }
}

fn sorted(mut players: Vec<PlayerUuid>) -> Vec<PlayerUuid> {
    players.sort_by_key(|uuid| uuid.as_str().to_string());
    players
}

// The lines have UUIDs, and the names of these members come back.
pub(super) fn promotions(actions: &[Action]) -> Vec<String> {
    let names = ["Steve", "Alex", "Bob", "Carl", "Dave"];
    let named = |line: &str| {
        let (uuid, rank) = line.split_once(' ')?;
        let name = [STEVE, ALEX, BOB, CARL, DAVE]
            .iter()
            .position(|member| member.as_str() == uuid)?;
        Some(format!("{} {rank}", names[name]))
    };
    (actions.iter())
        .filter_map(|action| match action {
            Action::SendInGame(line) => line.strip_prefix("g setrank "),
            _ => None,
        })
        .map(|line| named(line).expect(line))
        .collect()
}

fn alerts(actions: &[Action]) -> Vec<&Action> {
    (actions.iter())
        .filter(|action| matches!(action, Action::Alert { .. }))
        .collect()
}

pub(super) fn unchecked(names: &str) -> Action {
    let text = format!(
        "Automatic ranks couldn't check the coleweight of {names}, so they stay at their rank. The next daily run tries again."
    );
    alert(AlertKind::AutoRanksUnchecked, &text, YELLOW)
}

// The reads have no fixed order, so a test learns from the read whom the alert names.
fn name_of(uuid: PlayerUuid) -> &'static str {
    let names = [
        (ALEX, "Alex"),
        (BOB, "Bob"),
        (CARL, "Carl"),
        (STEVE, "Steve"),
    ];
    let (_, name) = names
        .into_iter()
        .find(|(player, _)| *player == uuid)
        .unwrap();
    name
}

fn places(places: &[(PlayerUuid, u32)]) -> impl Fn(PlayerUuid) -> Event {
    move |uuid| {
        let place = places.iter().find(|(player, _)| *player == uuid);
        fetched(
            coleweight(uuid),
            &at_place(place.map_or(17_745, |(_, place)| *place)),
        )
    }
}

#[test]
fn the_daily_run_reads_each_member_on_the_ladder_and_promotes_by_place() {
    let (mut core, now, listed) = running(member_elite_officer());
    let hidden_carl = |uuid| match uuid {
        ALEX => fetched(coleweight(ALEX), &at_place(5_000)),
        BOB => fetched(coleweight(BOB), &at_place(5_001)),
        CARL => fetched(coleweight(CARL), &hidden()),
        uuid => fetched(coleweight(uuid), GOOD),
    };
    let (_, read, all) = answer_reads(&mut core, listed, now, hidden_carl);
    assert_eq!(sorted(read), sorted(ON_THE_LADDER.into()));
    assert_eq!(promotions(&all), ["Alex Elite"]);
    assert_eq!(alerts(&all), Vec::<&Action>::new());
}

#[test]
fn the_audit_of_a_promotion_names_the_place_that_the_rule_asks_for() {
    let rules = vec![
        rule("Member", None, None, None),
        RankRule {
            global_place: Some(5_000),
            ..rule("Elite", None, Some(200), None)
        },
    ];
    let (mut core, now, listed) = running(rules);
    let (at, _, all) = answer_reads(&mut core, listed, now, places(&[(ALEX, 12)]));
    assert_eq!(promotions(&all), ["Alex Elite"]);
    let promoted = "[MVP+] Alex was promoted from Member to Elite";
    let replied = core.handle(line(promoted), at);
    let reason = "From Member to Elite, whose rule asks for 200 days in the guild and coleweight place in the top 5,000.";
    assert!(
        replied.iter().any(|action| matches!(action,
            Action::Audit { card, .. } if format!("{card:?}").contains(reason))),
        "{replied:?}"
    );
}

#[test]
fn the_reads_go_one_at_a_time_with_two_seconds_between_them() {
    let (mut core, now, listed) = running(member_elite_officer());
    assert_eq!(asked(&listed).len(), 1);
    let first = asked(&listed)[0].clone();
    // A slow answer holds up the next one.
    let slow = now + Duration::from_secs(8);
    assert_eq!(asked(&core.handle(Event::Tick, slow)), []);
    assert_eq!(asked(&core.handle(fetched(first, GOOD), slow)), []);
    let early = slow + Duration::from_millis(1_900);
    assert_eq!(asked(&core.handle(Event::Tick, early)), []);
    let next = core.handle(Event::Tick, slow + Duration::from_secs(2));
    assert_eq!(asked(&next).len(), 1);
}

#[test]
fn a_command_does_not_wait_behind_the_reads_of_the_run() {
    let (mut core, now, listed) = running(member_elite_officer());
    let on_the_way = asked(&listed);
    let typed = core.handle(steve_types("!cw"), now);
    let expected = if on_the_way == [coleweight(STEVE)] {
        vec![]
    } else {
        vec![coleweight(STEVE)]
    };
    assert_eq!(asked(&typed), expected);
}

#[test]
fn a_member_whose_read_failed_gets_no_promotion_and_holds_up_nobody_else() {
    // Elite asks for no place, and both members meet it.
    let rules = vec![
        rule("Member", None, None, None),
        rule("Elite", None, Some(200), None),
        placed("Officer", 100),
    ];
    let bob_fails = |status| {
        move |uuid| match uuid {
            BOB => answered(coleweight(BOB), status, GOOD),
            uuid => fetched(coleweight(uuid), GOOD),
        }
    };
    let (mut core, now, listed) = running(rules);
    let (_, players, all) = answer_reads(&mut core, listed, now, bob_fails(502));
    assert_eq!(players.len(), 4);
    assert_eq!(promotions(&all), ["Alex Elite"]);
    assert_eq!(alerts(&all), [&unchecked("Bob")]);
    // The alert comes back only after a run without a failed read.
    let day = |core: &mut Core, count: u32, status| {
        let start = now + (DAY + HOUR) * count;
        let started = core.handle(Event::Tick, start);
        let (later, listed) = read(core, started, start);
        let (_, read, all) = answer_reads(core, listed, later, bob_fails(status));
        assert_eq!(read.len(), 4, "day {count}");
        all.iter()
            .filter(|action| {
                matches!(
                    action,
                    Action::Alert {
                        kind: AlertKind::AutoRanksUnchecked,
                        ..
                    }
                )
            })
            .count()
    };
    assert_eq!(day(&mut core, 1, 502), 0);
    assert_eq!(day(&mut core, 2, 200), 0);
    assert_eq!(day(&mut core, 3, 502), 1);
}

#[test]
fn the_alert_names_every_member_whose_read_failed() {
    let (mut core, now, listed) = running(member_elite_officer());
    let fails = |uuid| answered(coleweight(uuid), 200, r#"{"code":102}"#);
    let (_, _, all) = answer_reads(&mut core, listed, now, fails);
    assert_eq!(promotions(&all), Vec::<&str>::new());
    assert_eq!(alerts(&all), [&unchecked("Alex, Bob, Carl, Steve")]);
}

// The alert of a run in a guild with these members, whose reads all fail.
fn assert_names(members: &[&str], expected: &str) {
    let uuid = |at| PlayerUuid::parse(&format!("{at:032x}")).unwrap();
    let seen: Vec<_> = (members.iter().enumerate())
        .map(|(at, name)| (uuid(at + 1), *name, 1_600_000_000))
        .collect();
    let kept = Kept {
        rank_rules: member_elite_officer(),
        ..seen_members(&seen)
    };
    let start = with_coleweight((settings().with_auto_ranks(true), kept));
    let list = || members_with_dots(members, false);
    let (mut core, now, started) = logged_in_with(start, &GUILD_MASTER, list());
    let (later, listed) = read_list(&mut core, started, now, list());
    let fails = |uuid| answered(coleweight(uuid), 200, r#"{"code":101,"error":"Unknown1."}"#);
    let (_, read, all) = answer_reads(&mut core, listed, later, fails);
    assert_eq!(read.len(), members.len());
    assert!(all.contains(&unchecked(expected)), "{all:?}");
}

#[test]
fn the_alert_names_ten_members_at_most_and_counts_the_rest() {
    let twelve = [
        "Lucy", "Kate", "Jack", "Iris", "Hugo", "Gwen", "Finn", "Emma", "Dora", "Cody", "Beth",
        "Adam",
    ];
    let ten = "Adam, Beth, Cody, Dora, Emma, Finn, Gwen, Hugo, Iris, Jack";
    assert_names(&["Adam"], "Adam");
    assert_names(&["Cody", "Adam", "Beth"], "Adam, Beth, Cody");
    assert_names(&twelve[2..], ten);
    assert_names(&twelve, &format!("{ten}, and 2 more"));
}

#[test]
fn the_alert_shows_a_name_with_underscores_whole() {
    assert_names(&["__m9__"], r"\_\_m9\_\_");
}

// The reads of a big guild take minutes, so the connection can end meanwhile.
#[test]
fn a_disconnect_during_the_reads_holds_the_promotions_until_the_bridge_is_back() {
    let (mut core, now, listed) = running(member_elite_officer());
    core.handle(Event::Disconnected(Side::Minecraft), now);
    let answer = places(&[(ALEX, 1_000)]);
    let (at, players, all) = answer_reads(&mut core, listed, now, answer);
    assert_eq!(players.len(), 4);
    assert_eq!(promotions(&all), Vec::<&str>::new());
    let connected = core.handle(Event::Connected(Side::Minecraft), at);
    // The list shows that the bridge account is still in the guild.
    let (listed_at, mut back) = read(&mut core, connected, at);
    for second in 0..20 {
        back.extend(core.handle(Event::Tick, listed_at + Duration::from_secs(second)));
    }
    assert_eq!(promotions(&back), ["Alex Elite"]);
}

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
    assert_eq!(alerts(&all), [&unchecked(name_of(first))]);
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
    assert_eq!(alerts(&all), [&unchecked("Bob, Carl, Steve")]);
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
    assert_eq!(alerts(&all), [&unchecked("Alex, Bob, Carl, Steve")]);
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
            assert_eq!(alerts(&waited), [&unchecked("Alex, Bob, Carl, Steve")]);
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
    assert_eq!(alerts(&all), [&unchecked(&names.join(", "))]);
}

// Save starts the failed reads again, and the run still waits 5 minutes at most.
#[test]
fn a_preview_during_a_run_does_not_make_the_run_wait_longer() {
    let (mut core, now, listed) = running(member_elite_officer());
    let at = |seconds| now + Duration::from_secs(seconds);
    let wait = Some(Duration::from_secs(200));
    let [Fetch::Coleweight(first)] = asked(&listed)[..] else {
        panic!("{listed:?}");
    };
    core.handle(throttled(first, wait), now);
    let open = member_press("open:auto_ranks", &[], &[ADMIN_ROLE], false, "t1");
    core.handle(open, at(190));
    core.handle(panel_press("auto_ranks:save", &[], "b1"), at(190));
    let next = core.handle(Event::Tick, at(200));
    let [Fetch::Coleweight(second)] = asked(&next)[..] else {
        panic!("{next:?}");
    };
    let ended = core.handle(throttled(second, wait), at(200));
    assert_eq!(alerts(&ended), [&unchecked("Alex, Bob, Carl, Steve")]);
}

#[test]
fn while_coleweight_is_off_nobody_moves_to_a_rank_with_a_place_and_the_others_go_on() {
    let rules = vec![
        rule("Member", None, None, None),
        rule("Elite", None, Some(200), None),
        RankRule {
            global_place: Some(5_000),
            ..rule("Officer", None, Some(1), None)
        },
    ];
    let (mut core, now, started) = logged_in(on(rules));
    let (later, listed) = read(&mut core, started, now);
    assert_eq!(asked(&listed), []);
    let sent = sends_over_time(&mut core, listed, later);
    assert_eq!(promotions(&sent)[0], "Alex Elite");
    let problem =
        "⚠️ **Nobody can move up to Officer** while coleweight is off on the Commands page.";
    let open = member_press("open:auto_ranks", &[], &[ADMIN_ROLE], false, "t1");
    let opened = core.handle(open, later);
    let page = panel_of(&opened);
    assert!(
        text(page).contains(&format!("> {problem}")),
        "{}",
        text(page)
    );
    assert_eq!(page.color, YELLOW);
    let overview = core.handle(panel_press("area:overview", &[], "b1"), later);
    assert!(text(panel_of(&overview)).contains(&format!("↳ {problem}")));
}

// The place rule no longer counts, and the run ends with what the other rules give.
#[test]
fn turning_coleweight_off_during_a_run_stops_its_reads() {
    let rules = vec![
        rule("Member", None, None, None),
        rule("Elite", None, Some(200), None),
        placed("Officer", 100),
    ];
    let (mut core, now, listed) = running(rules);
    let [on_the_way] = &asked(&listed)[..] else {
        panic!("{listed:?}");
    };
    core.handle(
        member_press("open:commands", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    let mut all = core.handle(panel_press("toggle:coleweight.enabled", &[], "b1"), now);
    all.extend(core.handle(fetched(on_the_way.clone(), GOOD), now));
    for second in 1..20 {
        all.extend(core.handle(Event::Tick, now + Duration::from_secs(second)));
    }
    assert_eq!(asked(&all), []);
    assert_eq!(promotions(&all)[0], "Alex Elite");
}

#[test]
fn a_run_without_a_place_rule_reads_no_coleweight() {
    let rules = vec![
        rule("Member", None, None, None),
        rule("Elite", None, Some(200), None),
    ];
    let (mut core, now, listed) = running(rules);
    let (_, read, _) = answer_reads(&mut core, listed, now, places(&[]));
    assert_eq!(read, []);
}
