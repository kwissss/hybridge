use super::auto_rank_runs::{logged_in, logged_in_with, read_list};
use super::auto_ranks::{guild, profile, ranked_list, rule};
use super::best_levels::new_profile_selected;
use super::coleweight::{at_place, coleweight};
use super::coleweight_ranks::{placed, promotions, with_coleweight};
use super::game_lines::GUILD_MASTER;
use super::members_page::{BRIDGE_ACCOUNT, fetches};
use super::next_ranks::{asked, member_start, start, with_guild_data, without_join_dates};
use super::own_permissions::NO_PERMISSIONS;
use super::player_directory::guild_with;
use super::rank_graces::{DAY, carls_grace, demoting, graces, none};
use super::rank_holds::run_with_two_promotions;
use super::*;

const HOUR: Duration = Duration::from_secs(3_600);
const GETS_ELITE: &str = "They get Elite now.";

fn elite(experience: Option<u32>, days: Option<u32>, level: Option<u32>) -> Vec<RankRule> {
    vec![member_start(), rule("Elite", experience, days, level)]
}

fn ready(start: (Settings, Kept)) -> (Core, Instant) {
    let (core, now, _) = logged_in(start);
    (core, now)
}

// Everything that a question causes once each of its reads got its answer.
pub(super) fn check(
    core: &mut Core,
    question: Event,
    answers: &impl Fn(&Fetch) -> Event,
    now: Instant,
) -> Vec<Action> {
    let mut all = Vec::new();
    let mut actions = core.handle(question, now);
    while !actions.is_empty() {
        let reads: Vec<Event> = fetches(&actions).into_iter().map(answers).collect();
        all.append(&mut actions);
        for read in reads {
            actions.extend(core.handle(read, now));
        }
    }
    all
}

pub(super) fn failed(fetch: &Fetch) -> Event {
    fetched_with_limit(fetch.clone(), 500, "", None)
}

// The text of the last answer card.
pub(super) fn answered(actions: &[Action]) -> String {
    let mut cards = actions.iter().filter_map(|action| match action {
        Action::EditResponse { card, .. } => Some(whole_text(card)),
        _ => None,
    });
    cards.next_back().expect("an answer")
}

// The sentence about a rank on the card, and the ranks that the game lines give.
pub(super) fn outcome(
    core: &mut Core,
    checked: Vec<Action>,
    now: Instant,
) -> (Option<String>, Vec<String>) {
    let card = answered(&checked);
    let said = (card.lines())
        .find(|line| line.starts_with("They get "))
        .map(String::from);
    let sent = sends_over_time(core, checked, now);
    let lines = promotions(&sent);
    (said, lines)
}

fn gives_elite() -> (Option<String>, Vec<String>) {
    (Some(GETS_ELITE.into()), vec!["Alex Elite".into()])
}

fn nothing() -> (Option<String>, Vec<String>) {
    (None, vec![])
}

// Alex has level 200, 60,000 guild experience in 7 days, 231 days in the guild, and place 5,000.
fn alexs(fetch: &Fetch) -> Event {
    let body = match fetch {
        Fetch::Profiles(uuid) => profile(*uuid, 20_000),
        Fetch::Coleweight(_) => at_place(5_000),
        _ => guild(),
    };
    fetched(fetch.clone(), &body)
}

#[test]
fn a_check_promotes_at_once_when_the_condition_is_met() {
    let cases = [
        (
            "level",
            elite(None, None, Some(200)),
            elite(None, None, Some(201)),
        ),
        (
            "experience",
            elite(Some(60_000), None, None),
            elite(Some(60_001), None, None),
        ),
        (
            "days",
            elite(None, Some(231), None),
            elite(None, Some(232), None),
        ),
        (
            "place",
            vec![member_start(), placed("Elite", 5_000)],
            vec![member_start(), placed("Elite", 4_999)],
        ),
    ];
    for (name, met, open) in cases {
        for (rules, expected) in [(met, gives_elite()), (open, nothing())] {
            let (mut core, now) = ready(with_coleweight(start(rules)));
            let checked = check(&mut core, asked("Alex"), &alexs, now);
            assert_eq!(outcome(&mut core, checked, now), expected, "{name}");
        }
    }
}

#[test]
fn a_check_promotes_by_the_level_of_the_best_profile() {
    let new_profile = |fetch: &Fetch| fetched(fetch.clone(), &new_profile_selected(ALEX));
    for (level, expected) in [(539, gives_elite()), (540, nothing())] {
        let (mut core, now) = ready(start(elite(None, None, Some(level))));
        let checked = check(&mut core, asked("Alex"), &new_profile, now);
        assert_eq!(outcome(&mut core, checked, now), expected, "{level}");
    }
}

// The kept value would give the rank.
#[test]
fn a_failed_read_promotes_nobody_from_a_kept_value() {
    let kept_experience = {
        let (core, now) = with_guild_data(start(elite(Some(60_000), None, None)));
        (core, now + HOUR)
    };
    let kept_place = {
        let rules = vec![member_start(), placed("Elite", 5_000)];
        let (settings, kept) = with_coleweight(start(rules));
        let place = CheckedPlace {
            uuid: ALEX,
            at: wall(0),
            place: Some(5_000),
        };
        let coleweight = ColeweightHistory {
            places: vec![place],
            ..ColeweightHistory::default()
        };
        ready((settings, Kept { coleweight, ..kept }))
    };
    let no_join_date = ready(without_join_dates(start(elite(None, Some(231), None))));
    let cases = [
        (
            "level",
            ready(start(elite(None, None, Some(200)))),
            Fetch::Profiles(ALEX),
            "SkyBlock level 200 (not checked). The Hypixel API is not available. Try again later.",
        ),
        (
            "experience",
            kept_experience,
            Fetch::Guild(BRIDGE_ACCOUNT),
            "60,000 guild experience in 7 days (not checked). The Hypixel API is not available. Try again later.",
        ),
        (
            "place",
            kept_place,
            coleweight(ALEX),
            "Top 5,000 in Coleweight (not checked). The Coleweight service didn't answer. Try again later.",
        ),
        (
            "days",
            no_join_date,
            Fetch::Guild(BRIDGE_ACCOUNT),
            "231 days in the guild (not checked). The Hypixel API is not available. Try again later.",
        ),
    ];
    for (name, (mut core, now), read, unknown) in cases {
        let checked = check(&mut core, asked("Alex"), &failed, now);
        assert_eq!(fetches(&checked), [&read], "{name}");
        let card = answered(&checked);
        assert_eq!(
            card,
            format!("**Alex**'s next rank is **Elite**.\n⚠️ {unknown}")
        );
        assert_eq!(outcome(&mut core, checked, now), nothing(), "{name}");
    }
}

// Another member's question on Discord, whose cooldown is their own.
fn asked_by(user: u64, player: &str) -> Event {
    let mut event = asked(player);
    if let Event::SlashCommand(slash) = &mut event {
        slash.user = NonZeroU64::new(user).unwrap();
    }
    event
}

#[test]
fn a_check_of_another_member_promotes_that_member_and_the_entry_names_who_asked() {
    let typed = line("Guild > [VIP] Steve [Officer]: !nextrank Alex");
    for (question, by) in [(typed, "Steve"), (asked_by(8, "Alex"), "<@8>")] {
        let (mut core, now) = ready(start(elite(None, None, Some(200))));
        let checked = check(&mut core, question, &alexs, now);
        let sent = sends_over_time(&mut core, checked, now);
        assert_eq!(promotions(&sent), ["Alex Elite"], "{by}");
        let promoted = "[MVP+] Alex was promoted from Member to Elite";
        let confirmed = core.handle(line(promoted), now + Duration::from_secs(5));
        assert_eq!(
            entry_texts(&confirmed),
            [format!(
                "📈\u{2002}**Member promoted**\n\
                 **Player** · Alex\n\
                 **Before** · Member\n\
                 **After** · Elite\n\
                 **By** · Automatic ranks, asked by {by}\n\
                 **Reason** · Elite asks for SkyBlock level 200."
            )]
        );
    }
}

#[test]
fn two_checks_that_wait_for_one_read_send_one_promotion() {
    let (mut core, now) = ready(start(elite(None, None, Some(200))));
    core.handle(asked_by(7, "Alex"), now);
    core.handle(asked_by(8, "Alex"), now);
    let actions = core.handle(alexs(&Fetch::Profiles(ALEX)), now);
    let promised = (actions.iter())
        .filter(|action| {
            matches!(action, Action::EditResponse { card, .. }
                if whole_text(card).lines().any(|line| line == GETS_ELITE))
        })
        .count();
    assert_eq!(promised, 2);
    assert_eq!(outcome(&mut core, actions, now), gives_elite());
}

#[test]
fn a_check_sends_no_second_promotion_until_hypixel_answers_the_first() {
    let (mut core, now) = ready(start(elite(None, None, Some(200))));
    let checked = check(&mut core, asked("Alex"), &alexs, now);
    assert_eq!(outcome(&mut core, checked, now), gives_elite());
    let refusal = line("Alex is not in your guild!");
    let later = now + Duration::from_secs(6);
    let checked = check(&mut core, asked("Alex"), &alexs, later);
    assert!(answered(&checked).lines().any(|line| line == GETS_ELITE));
    assert_eq!(promotions(&checked), Vec::<&str>::new());
    core.handle(refusal, later);
    let later = later + Duration::from_secs(3);
    let checked = check(&mut core, asked("Alex"), &alexs, later);
    assert_eq!(outcome(&mut core, checked, later), gives_elite());
}

#[test]
fn a_check_answers_with_the_rank_that_the_daily_run_is_giving() {
    let (mut core, now) = run_with_two_promotions();
    let checked = check(&mut core, asked("Carl"), &alexs, now);
    let expected = (
        Some("They get Officer now.".into()),
        vec!["Carl Officer".into()],
    );
    assert_eq!(outcome(&mut core, checked, now), expected);
}

// Bob's line is out, and the lines of Carl and Alex wait behind it.
#[test]
fn a_check_leaves_the_waiting_promotion_of_another_member_to_an_officers_demotion() {
    let rules = vec![member_start(), rule("Officer", None, Some(231), None)];
    let rules = [rules, vec![rule("Elite", None, Some(1), None)]].concat();
    let (mut core, now) = ready(start(rules));
    let mut actions = Vec::new();
    for (user, player) in [(6, "Bob"), (7, "Carl"), (8, "Alex")] {
        actions.extend(core.handle(asked_by(user, player), now));
    }
    actions.extend(core.handle(alexs(&Fetch::Guild(BRIDGE_ACCOUNT)), now));
    let demoted = "[MVP] Carl was demoted from Elite to Member";
    actions.extend(core.handle(line(demoted), now));
    let sent = sends_over_time(&mut core, actions, now);
    assert_eq!(promotions(&sent), ["Bob Officer", "Alex Officer"]);
}

#[test]
fn a_check_that_may_not_promote_promises_nothing() {
    let days = || elite(None, Some(231), None);
    let with_list = |rules, permissions: &[&str]| {
        let (core, now, _) = logged_in_with(start(rules), permissions, ranked_list());
        (core, now)
    };
    let held = {
        let (mut core, now) = with_list(days(), &GUILD_MASTER);
        core.handle(line("[MVP+] Alex was demoted from Elite to Member"), now);
        (core, now)
    };
    let offline = {
        let (mut core, now) = with_list(days(), &GUILD_MASTER);
        core.handle(Event::Disconnected(Side::Minecraft), now);
        (core, now)
    };
    let master = vec![member_start(), rule("Guild Master", None, Some(1), None)];
    let cases = [
        (
            "may promote",
            with_list(days(), &GUILD_MASTER),
            gives_elite(),
        ),
        ("held", held, nothing()),
        ("out of reach", with_list(master, &GUILD_MASTER), nothing()),
        (
            "no permission",
            with_list(days(), &NO_PERMISSIONS),
            nothing(),
        ),
        ("offline", offline, nothing()),
    ];
    for (name, (mut core, now), expected) in cases {
        let checked = check(&mut core, asked("Alex"), &alexs, now);
        assert_eq!(outcome(&mut core, checked, now), expected, "{name}");
    }
}

// Carl is Elite, whose place he lost. The time is when the daily run is due. The
// places are read already, so the run ends before the wait for Hypixel's answer does.
fn carl_lost_his_place(experience: u32, grace: Option<GracePeriod>) -> (Core, Instant) {
    let rules = vec![
        member_start(),
        placed("Elite", 5_000),
        rule("Officer", Some(experience), None, None),
    ];
    let (settings, kept) = demoting(rules);
    let place = |uuid, place| CheckedPlace {
        uuid,
        at: wall(80_000),
        place: Some(place),
    };
    let places = vec![
        place(ALEX, 17_745),
        place(BOB, 17_745),
        place(CARL, 5_431),
        place(STEVE, 1),
    ];
    let kept = Kept {
        ranks_adopted: true,
        given_ranks: vec![GivenRank {
            uuid: CARL,
            rank: "Elite".into(),
        }],
        grace_periods: grace.into_iter().collect(),
        last_rank_run: Some(wall(0)),
        coleweight: ColeweightHistory {
            places,
            ..ColeweightHistory::default()
        },
        ..kept
    };
    let (core, now) = ready((settings, kept));
    (core, now + DAY - Duration::from_secs(4))
}

// Carl's other answers, such as the place that the run reads again before a demotion.
fn carls(fetch: &Fetch) -> Event {
    match fetch {
        Fetch::Coleweight(_) => fetched(fetch.clone(), &at_place(5_431)),
        _ => alexs(fetch),
    }
}

// Handles the events of a run that ends a few seconds after `now`, and gives all that it causes.
fn run_ends(core: &mut Core, started: Vec<Action>, now: Instant) -> Vec<Action> {
    let (later, mut actions) = read_list(core, started, now, ranked_list());
    let mut all = Vec::new();
    for second in 0..3 {
        let at = later + Duration::from_secs(second);
        actions.extend(core.handle(Event::Tick, at));
        let reads: Vec<Event> = fetches(&actions).into_iter().map(carls).collect();
        all.append(&mut actions);
        for read in reads {
            actions.extend(core.handle(read, at));
        }
    }
    all.extend(actions);
    all
}

// The promotion that the check gave is still on its way when the run starts.
#[test]
fn a_run_that_starts_while_a_check_promotes_neither_demotes_nor_warns_the_member() {
    for grace in [None, Some(carls_grace(1, None))] {
        let warned = grace.is_none();
        let (mut core, due) = carl_lost_his_place(90_001, grace);

        let rich = |fetch: &Fetch| {
            if *fetch != Fetch::Guild(BRIDGE_ACCOUNT) {
                return carls(fetch);
            }
            let members = [(BRIDGE_ACCOUNT, 0), (ALEX, 0), (BOB, 0), (CARL, 90_001)];
            fetched(fetch.clone(), &guild_with(&members))
        };
        check(&mut core, asked("Alex"), &rich, due - HOUR);
        let at = due - Duration::from_secs(1);
        let checked = check(&mut core, asked("Carl"), &rich, at);
        assert_eq!(promotions(&checked), ["Carl Officer"]);
        let started = core.handle(Event::Tick, due);
        let ran = run_ends(&mut core, started, due);
        assert_eq!(promotions(&ran), Vec::<&str>::new(), "{warned}");
        assert_eq!(graces(&ran), none(), "{warned}");
    }
}

#[test]
fn a_run_that_waits_while_a_check_promotes_sends_no_second_promotion() {
    let (mut core, due) = carl_lost_his_place(90_000, Some(carls_grace(1, None)));

    let mut started = core.handle(Event::Tick, due);
    let checked = check(&mut core, asked("Carl"), &alexs, due);
    assert!(answered(&checked).ends_with("They get Officer now."));
    started.extend(checked);
    let ran = run_ends(&mut core, started, due);
    let sent = promotions(&ran);
    assert!(sent.is_empty(), "{sent:?}");
}

#[test]
fn the_entry_of_a_promotion_lists_all_the_conditions_of_the_rule() {
    let (mut core, now) = ready(start(elite(Some(50_000), Some(200), Some(150))));
    let checked = check(&mut core, asked("Alex"), &alexs, now);
    let sent = sends_over_time(&mut core, checked, now);
    assert_eq!(promotions(&sent), ["Alex Elite"]);
    let promoted = "[MVP+] Alex was promoted from Member to Elite";
    let confirmed = core.handle(line(promoted), now + Duration::from_secs(5));
    let entry = entry_texts(&confirmed).concat();
    let reason = "Elite asks for 50,000 guild experience in 7 days, 200 days in the guild, and SkyBlock level 150.";
    assert!(entry.ends_with(reason), "{entry}");
}
