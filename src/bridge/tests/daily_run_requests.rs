// The daily run of automatic ranks sends no request to the Hypixel API, so it judges only days in
// the guild and coleweight places.
use super::auto_rank_runs::{logged_in, logged_in_with, on};
use super::auto_ranks::{MOJANG_DAVE, list_with_dave, preview, ranked_list, rule};
use super::coleweight::{asked, at_place, coleweight};
use super::coleweight_ranks::{answer_reads, placed, promotions, with_coleweight};
use super::game_lines::GUILD_MASTER;
use super::joining_page::private_text;
use super::members_page::{BRIDGE_ACCOUNT, feed, fetches, list_of, listed};
use super::panel::{member_press, panel_of, panel_press, text};
use super::purge::buttons;
use super::rank_graces::Read::Place;
use super::rank_graces::{Guild, WEEK_LATER, carl_at, carls_grace, graces, written};
use super::*;
use crate::bridge::fetches::Source;

const DAY: Duration = Duration::from_secs(86_400);
const HOUR: Duration = Duration::from_secs(3_600);
const SPACING: Duration = Duration::from_secs(6);

fn hypixel_requests(actions: &[Action]) -> Vec<&Fetch> {
    let mut requests = fetches(actions);
    requests.retain(|fetch| fetch.source() == Source::Hypixel);
    requests
}

pub(super) fn level_and_place(rank: &str, place: u32) -> RankRule {
    RankRule {
        level: Some(1),
        ..placed(rank, place)
    }
}

// A rule of each kind. Alex and Bob are members, Carl is Elite, and Steve is an officer.
fn every_kind() -> Vec<RankRule> {
    vec![
        rule("Member", None, None, None),
        level_and_place("Elite", 5_000),
        rule("Officer", Some(50_000), None, None),
    ]
}

fn open_page(core: &mut Core, now: Instant) -> Vec<Action> {
    let open = member_press("open:auto_ranks", &[], &[ADMIN_ROLE], false, "t1");
    core.handle(open, now)
}

fn asks_for_the_list(actions: &[Action]) -> bool {
    actions.contains(&Action::SendInGame("g members".into()))
}

fn run_times(actions: &[Action]) -> Vec<Option<SystemTime>> {
    (actions.iter())
        .filter_map(|action| match action {
            Action::Save(Part::LastRankRun(at)) => Some(*at),
            _ => None,
        })
        .collect()
}

// What the first run sends to the game, with this answer of ninjune.dev for each member.
fn first_run(
    start: (Settings, Kept),
    list: fn() -> Vec<Event>,
    place: impl Fn(PlayerUuid) -> u32,
) -> Vec<String> {
    let (mut core, now, started) = logged_in_with(start, &GUILD_MASTER, list());
    let mut all = sends_over_time(&mut core, started, now);
    assert!(asks_for_the_list(&all), "{all:?}");
    let later = now + SPACING;
    let listed = feed(&mut core, list(), later);
    let answer = |uuid| fetched(coleweight(uuid), &at_place(place(uuid)));
    let (end, _, ran) = answer_reads(&mut core, listed, later, answer);
    all.extend(sends_over_time(&mut core, ran, end));
    promotions(&all).into_iter().map(String::from).collect()
}

// No member has a link, so nothing but a timer could ask about them.
#[test]
fn two_days_of_automatic_ranks_send_no_request_to_the_hypixel_api() {
    let (mut core, now, mut actions) = logged_in(with_coleweight(on(every_kind())));
    let (mut runs, mut lists) = (0, 0);
    let mut all = Vec::new();
    for second in (0..=2 * 86_400 + 60).step_by(5) {
        let at = now + Duration::from_secs(second);
        actions.extend(core.handle(Event::Tick, at));
        while !actions.is_empty() {
            let mut next = Vec::new();
            if asks_for_the_list(&actions) {
                lists += 1;
                next.extend(feed(&mut core, ranked_list(), at));
            }
            for fetch in asked(&actions) {
                next.extend(core.handle(fetched(fetch, &at_place(17_745)), at));
            }
            runs += run_times(&actions).len();
            all.append(&mut actions);
            actions = next;
        }
    }
    assert_eq!(hypixel_requests(&all), Vec::<&Fetch>::new());
    // The runs are not idle: each asks for the member list, and the places of four members.
    assert_eq!(runs, 3);
    assert!(lists >= 3, "{lists}");
    assert_eq!(asked(&all).len(), 12);
}

#[test]
fn a_join_asks_the_hypixel_api_nothing() {
    let (settings, kept) = with_coleweight(on(every_kind()));
    let kept = Kept {
        last_rank_run: Some(wall(0)),
        ..kept
    };
    let (mut core, now) = ready_core_with((settings, kept));
    let mut actions = core.handle(line("Dave joined the guild!"), now);
    actions.extend(core.handle(fetched(Fetch::UuidOfName("dave".into()), MOJANG_DAVE), now));
    // The join was seen, because it gives the join date.
    let saved = |action: &Action| matches!(action, Action::Save(Part::JoinDates(_)));
    assert!(actions.iter().any(saved), "{actions:?}");
    assert_eq!(hypixel_requests(&actions), Vec::<&Fetch>::new());
}

#[test]
fn the_open_page_reads_the_guild_once_and_no_player() {
    let (settings, kept) = with_coleweight(on(every_kind()));
    let (mut core, now, _) = logged_in((settings.with_auto_ranks(false), kept));
    let opened = open_page(&mut core, now);
    let guild = Fetch::Guild(BRIDGE_ACCOUNT);
    let requests = hypixel_requests(&opened);
    assert_eq!(requests.iter().filter(|fetch| ***fetch == guild).count(), 1);
    assert!(
        (requests.iter()).all(|fetch| **fetch == guild || **fetch == Fetch::KeyCheck),
        "{requests:?}"
    );
    let mut after = core.handle(fetched(Fetch::KeyCheck, r#"{"success":true}"#), now);
    after.extend(core.handle(fetched(guild, &super::auto_ranks::guild()), now));
    after.extend(feed(&mut core, ranked_list(), now + SPACING));
    let later = now + SPACING * 2;
    let conditions = ["off", "off", "200", "5000"];
    for event in [
        panel_press("auto_ranks:conditions:Elite", &conditions, "b1"),
        panel_press("auto_ranks:save", &[], "b2"),
    ] {
        after.extend(core.handle(event, later));
    }
    let (end, read, all) = answer_reads(&mut core, after, later, |uuid| {
        fetched(coleweight(uuid), &at_place(17_745))
    });
    assert_eq!(read.len(), 4);
    let confirmed = core.handle(panel_press("auto_ranks:confirm", &[], "b3"), end);
    let saved = |action: &Action| matches!(action, Action::Save(Part::RankRules(_)));
    assert!(confirmed.iter().any(saved), "{confirmed:?}");
    assert_eq!(hypixel_requests(&all), Vec::<&Fetch>::new());
    assert_eq!(hypixel_requests(&confirmed), Vec::<&Fetch>::new());
}

#[test]
fn the_run_gives_the_ranks_whose_rules_ask_only_for_days_and_a_place() {
    let start = || rule("Member", None, None, None);
    let days = |rank| rule(rank, None, Some(200), None);
    let days_and_place = RankRule {
        days: Some(200),
        ..placed("Elite", 5_000)
    };
    let days_and = |experience, level| rule("Elite", experience, Some(200), level);
    let cases = [
        (
            "days",
            vec![start(), days("Elite")],
            &["Alex Elite", "Bob Elite"][..],
        ),
        (
            "a place",
            vec![start(), placed("Elite", 5_000)],
            &["Alex Elite"],
        ),
        (
            "days and a place",
            vec![start(), days_and_place],
            &["Alex Elite"],
        ),
        ("a level", vec![start(), days_and(None, Some(1))], &[]),
        (
            "guild experience",
            vec![start(), days_and(Some(1), None)],
            &[],
        ),
        (
            "past a level, also for the holder of that rank",
            vec![start(), days_and(None, Some(1)), days("Officer")],
            &["Alex Officer", "Bob Officer", "Carl Officer"],
        ),
    ];
    for (name, rules, sent) in cases {
        let start = with_coleweight(on(rules));
        let place = |uuid| if uuid == ALEX { 5_000 } else { 17_745 };
        assert_eq!(first_run(start, ranked_list, place), sent, "{name}");
    }
}

#[test]
fn a_lost_place_demotes_from_a_rank_that_asks_for_a_level_too() {
    let mut guild = Guild::new(vec![
        rule("Member", None, None, None),
        level_and_place("Elite", 5_000),
    ]);
    let ran = guild.run(0, &carl_at(Place(5_431)));
    assert_eq!(graces(&ran), written(carls_grace(WEEK_LATER, None)));
    let ran = guild.run(7, &carl_at(Place(5_431)));
    assert_eq!(promotions(&ran), ["Carl Member"]);
}

// Alex got Elite by hand since the list that the page asked for a few seconds before.
#[test]
fn each_run_asks_for_a_fresh_member_list_however_new_the_guild_data_is() {
    let rules = vec![
        rule("Member", None, None, None),
        rule("Elite", None, Some(200), None),
    ];
    let (settings, kept) = on(rules);
    // The run is due 26 seconds after the login.
    let kept = Kept {
        last_rank_run: Some(wall(30) - DAY),
        ..kept
    };
    let (mut core, now, _) = logged_in((settings, kept));
    let opened = open_page(&mut core, now);
    let read = sends_over_time(&mut core, opened, now);
    assert!(asks_for_the_list(&read), "{read:?}");
    feed(&mut core, ranked_list(), now + SPACING);
    let answer = fetched(Fetch::Guild(BRIDGE_ACCOUNT), &super::auto_ranks::guild());
    core.handle(answer, now + SPACING);
    let due = now + Duration::from_secs(26);
    let started = core.handle(Event::Tick, due);
    assert!(started.contains(&Action::Save(Part::LastRankRun(Some(wall(30))))));
    let sent = sends_over_time(&mut core, started, due);
    assert_eq!(sent, [Action::SendInGame("g members".into())]);
    let alex_is_elite = list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line("                             -- Elite --"),
        listed("[MVP+] Alex ●  ", &[false]),
        line("                             -- Member --"),
        listed("[VIP] Bob ●  ", &[false]),
    ]);
    let later = due + SPACING;
    let ended = feed(&mut core, alex_is_elite, later);
    let sent = sends_over_time(&mut core, ended, later);
    assert_eq!(promotions(&sent), ["Bob Elite"]);
}

#[test]
fn a_run_without_a_uuid_for_every_member_runs_again_each_hour_with_one_alert() {
    let rules = vec![
        rule("Member", None, None, None),
        rule("Elite", None, Some(200), None),
    ];
    let (mut core, now, started) = logged_in_with(on(rules), &GUILD_MASTER, list_with_dave());
    let unavailable = || fetched_with_limit(Fetch::UuidOfName("dave".into()), 404, "", None);
    let ended = |core: &mut Core, started: Vec<Action>, at: Instant, list| {
        let mut all = sends_over_time(core, started, at);
        assert!(asks_for_the_list(&all), "{all:?}");
        let later = at + SPACING;
        all = feed(core, list, later);
        all.extend(core.handle(unavailable(), later));
        let alerts = (all.iter())
            .filter(|action| {
                matches!(action, Action::Alert { kind, .. } if *kind == AlertKind::AutoRanksSkipped)
            })
            .count();
        let runs = run_times(&all);
        let sent = sends_over_time(core, all, later);
        (alerts, promotions(&sent).len(), runs)
    };
    let first = ended(&mut core, started, now, list_with_dave());
    // A restart keeps the time, so the next run comes an hour after this one.
    assert_eq!(first, (1, 0, vec![Some(wall(2) + HOUR - DAY)]));
    let again = now + HOUR;
    let early = core.handle(Event::Tick, again - Duration::from_secs(60));
    assert_eq!(run_times(&early), []);
    let started = core.handle(Event::Tick, again);
    let (alerts, promoted, _) = ended(&mut core, started, again, list_with_dave());
    assert_eq!((alerts, promoted), (0, 0));
    let third = again + HOUR;
    let started = core.handle(Event::Tick, third);
    let (alerts, promoted, _) = ended(&mut core, started, third, ranked_list());
    assert_eq!((alerts, promoted), (0, 2));
}

const NO_KEY: &str = "-# Guild experience and SkyBlock levels need a Hypixel key.";
pub(super) const ASKED: &str = "-# The daily run doesn't give ranks with a SkyBlock level or guild experience. \
                     Members get them with `!nextrank`.";

#[test]
fn without_a_key_the_run_goes_on_and_a_level_rule_keeps_confirm_hidden() {
    let rules = || {
        vec![
            rule("Member", None, None, None),
            rule("Elite", None, None, Some(200)),
            rule("Officer", None, Some(200), None),
        ]
    };
    let without_key = |(settings, kept): (Settings, Kept)| (settings.with_lookups(false), kept);
    let start = without_key(on(rules()));
    let sent = first_run(start, ranked_list, |_| 1);
    assert_eq!(sent, ["Alex Officer", "Bob Officer", "Carl Officer"]);

    let (settings, kept) = without_key(on(rules()));
    let (mut core, now, _) = logged_in((settings.with_auto_ranks(false), kept));
    open_page(&mut core, now);
    let saved = core.handle(panel_press("auto_ranks:save", &[], "b1"), now);
    let page = panel_of(&saved);
    let shown = text(page);
    assert!(shown.contains(&format!("\n{NO_KEY}")), "{shown}");
    let labels: Vec<&str> = buttons(page).iter().map(|(label, ..)| *label).collect();
    assert!(!labels.contains(&"Confirm"), "{labels:?}");
    let refused = core.handle(panel_press("auto_ranks:confirm", &[], "b2"), now);
    let not_done = "The preview isn't done yet. Confirm once it shows every member.";
    assert_eq!(private_text(&refused), not_done);
}

#[test]
fn the_page_and_the_preview_say_which_ranks_members_have_to_ask_for() {
    let page_and_preview = |rules| {
        let (settings, kept) = on(rules);
        let (mut core, now, _) = logged_in((settings.with_auto_ranks(false), kept));
        let page = text(panel_of(&open_page(&mut core, now)));
        (page, preview(&mut core, now))
    };
    // Alex, Bob, and Carl meet the days of Officer. Elite asks for a level.
    let (page, shown) = page_and_preview(vec![
        rule("Member", None, None, None),
        rule("Elite", None, None, Some(1)),
        rule("Officer", None, Some(200), None),
    ]);
    assert!(
        page.ends_with(&format!("days in the guild\n{ASKED}")),
        "{page}"
    );
    let promotions = "**3 members would move up now.** Check the list, then confirm.\n\
                      Alex · Member → Officer\n\
                      Bob · Member → Officer\n\
                      Carl · Elite → Officer";
    assert!(
        shown.ends_with(&format!("{promotions}\n{ASKED}")),
        "{shown}"
    );
    let (page, shown) = page_and_preview(vec![
        rule("Member", None, None, None),
        rule("Elite", None, Some(200), None),
    ]);
    assert!(!page.contains("nextrank"), "{page}");
    assert!(!shown.contains("nextrank"), "{shown}");
}
