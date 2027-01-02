use super::lookups::{answered, answers, prefix_from};
use super::members_page::fetches;
use super::skyblock_events::{ELECTION, OPEN_ELECTION};
use super::*;

// Hypixel's chat changes a line with "ez", so the game line has an underscore.
const PAUL_LINE: &str =
    "Mayor Paul with Marauder, EZP_Z, and Benediction, minister Diana with Mythological Ritual.";
const JERRY_LINE: &str = "Mayor Jerry with Perkpocalypse, Statspocalypse, and Jerrypocalypse.";
const FAILED: &str = "The Hypixel API is not available. Try again later.";

fn typed(command: &str) -> Event {
    line(&format!("Guild > [VIP] Steve [Member]: {command}"))
}

// Each user has a cooldown of their own.
fn asked(user: u64) -> Event {
    prefix_from(user, "!mayor")
}

fn failures() -> [(&'static str, Event); 3] {
    let timeout = Event::Fetched(Fetched {
        fetch: Fetch::Election,
        result: Err("timed out".into()),
    });
    [
        ("timeout", timeout),
        ("error", answered(Fetch::Election, 503, "<html>")),
        ("unreadable", fetched(Fetch::Election, "{}")),
    ]
}

#[test]
fn mayor_answers_with_the_perks_and_the_minister_without_an_api_key() {
    for (body, text) in [(ELECTION, PAUL_LINE), (OPEN_ELECTION, JERRY_LINE)] {
        for asks in [typed("!mayor"), asked(7)] {
            let (mut core, now) =
                settled_core_with((settings().with_lookups(false), knows_steve()));
            let mut actions = core.handle(asks, now);
            assert_eq!(fetches(&actions), [&Fetch::Election]);
            actions.extend(core.handle(fetched(Fetch::Election, body), now));
            assert_eq!(answers(&mut core, actions, now), [gc(text)]);
        }
    }
}

#[test]
fn mayor_says_when_hypixel_does_not_answer() {
    for (label, failure) in failures() {
        let (mut core, now) = settled_core_with(knows_steve());
        core.handle(typed("!mayor"), now);
        let actions = core.handle(failure, now);
        assert_eq!(
            sends_over_time(&mut core, actions, now),
            [gc(FAILED)],
            "{label}"
        );
    }
}

// The five longest names of the captured perks, after the one of the minister.
#[test]
fn the_line_fits_in_the_game_with_5_perks_of_the_longest_names() {
    let mut json: serde_json::Value = serde_json::from_str(ELECTION).unwrap();
    json["mayor"]["name"] = "Finnegan".into();
    json["mayor"]["perks"] = [
        "Luck of the Sea 2.0",
        "Sharing is Caring",
        "Blooming Business",
        "A Time for Giving",
        "SLASHED Pricing",
    ]
    .map(|name| serde_json::json!({"name": name, "description": ""}))
    .to_vec()
    .into();
    let (mut core, now) = settled_core_with(knows_steve());
    core.handle(typed("!mayor"), now);
    let actions = core.handle(fetched(Fetch::Election, &json.to_string()), now);
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [gc(
            "Mayor Finnegan with Luck of the Sea 2.0, Sharing is Caring, Blooming Business, A Time for Giving, and SLASHED Pricing, minister Diana with Mythological Ritual."
        )]
    );
}

#[test]
fn an_answer_counts_for_5_minutes() {
    let (mut core, start) = settled_core();
    let at = |seconds| start + Duration::from_secs(seconds);
    assert_eq!(fetches(&core.handle(asked(1), start)), [&Fetch::Election]);
    // The read in flight answers both.
    assert_eq!(fetches(&core.handle(asked(2), start)), [] as [&Fetch; 0]);
    let actions = core.handle(fetched(Fetch::Election, ELECTION), at(1));
    assert_eq!(answers(&mut core, actions, at(1)).len(), 2);
    let cached = core.handle(asked(3), at(300));
    assert_eq!(fetches(&cached), [] as [&Fetch; 0]);
    assert_eq!(answers(&mut core, cached, at(300)), [gc(PAUL_LINE)]);
    assert_eq!(fetches(&core.handle(asked(4), at(301))), [&Fetch::Election]);
}

#[test]
fn a_failed_read_pauses_the_next_one_for_60_seconds() {
    for (label, failure) in failures() {
        let (mut core, start) = settled_core();
        let at = |seconds| start + Duration::from_secs(seconds);
        core.handle(asked(1), start);
        core.handle(failure, at(1));
        let paused = core.handle(asked(2), at(60));
        assert_eq!(fetches(&paused), [] as [&Fetch; 0], "{label}");
        assert!(
            answers(&mut core, paused, at(60)).contains(&gc(FAILED)),
            "{label}"
        );
        assert_eq!(
            fetches(&core.handle(asked(3), at(61))),
            [&Fetch::Election],
            "{label}"
        );
        let actions = core.handle(fetched(Fetch::Election, ELECTION), at(61));
        answers(&mut core, actions, at(61));
        let cached = core.handle(asked(4), at(70));
        assert_eq!(fetches(&cached), [] as [&Fetch; 0], "{label}");
        assert_eq!(
            answers(&mut core, cached, at(70)),
            [gc(PAUL_LINE)],
            "{label}"
        );
    }
}

#[test]
fn each_member_waits_10_seconds_between_two_answers() {
    let (mut core, start) = settled_core();
    let at = |seconds| start + Duration::from_secs(seconds);
    core.handle(asked(7), start);
    let first = core.handle(fetched(Fetch::Election, ELECTION), start);
    assert_eq!(answers(&mut core, first, start), [gc(PAUL_LINE)]);
    let early = core.handle(asked(7), at(9));
    assert_eq!(answers(&mut core, early, at(9)), []);
    // The first use counts, and not the one that got no answer.
    let later = core.handle(asked(7), at(15));
    assert_eq!(answers(&mut core, later, at(15)), [gc(PAUL_LINE)]);
}

const PAUL: &str = "### Paul is the new mayor\n**Marauder** · Dungeon reward chests are 20% cheaper.\n**EZPZ** · Gain 10 bonus score on dungeon runs.\n**Benediction** · Blessings are 25% stronger.";
const DIANA: &str = "### Diana is the minister\n**Mythological Ritual** · Minister Diana will sell the Griffin Pet, which lets you find Mythological Creatures and tons of unique items.";

fn year_before() -> String {
    let before = ELECTION.replace(r#""year": 532"#, r#""year": 531"#);
    assert_ne!(before, ELECTION);
    before
}

// The posts and the lines in the game after a command, with or without the read that it needs.
fn announced(core: &mut Core, user: u64, body: Option<&str>, now: Instant) -> Vec<Action> {
    let mut actions = core.handle(asked(user), now);
    assert_eq!(
        fetches(&actions).contains(&&Fetch::Election),
        body.is_some(),
        "{actions:?}"
    );
    if let Some(body) = body {
        actions.extend(core.handle(fetched(Fetch::Election, body), now));
    }
    let (mut seen, rest): (Vec<Action>, Vec<Action>) =
        (actions.into_iter()).partition(|action| matches!(action, Action::PostCard { .. }));
    let lines = answers(core, rest, now);
    seen.extend((lines.into_iter()).filter(|line| *line != gc(PAUL_LINE)));
    seen
}

#[test]
fn a_read_for_the_command_announces_a_new_mayor_only_while_the_news_is_on() {
    let news = [
        card_to(
            GUILD_CHANNEL,
            Card::new(GREEN, None, vec![PAUL.into(), DIANA.into()], Vec::new()),
        ),
        gc(
            "Paul is the new mayor with Marauder, EZP_Z, and Benediction. Diana is the minister with Mythological Ritual.",
        ),
    ];
    for (on, expected) in [(false, &news[..0]), (true, &news[..])] {
        let (mut core, start) = settled_core_with(settings().with_new_mayor(on));
        let later = start + Duration::from_secs(300);
        // While the news is on, it asked for this read at the start.
        core.handle(fetched(Fetch::Election, &year_before()), start);
        assert_eq!(announced(&mut core, 1, None, start), [], "{on}");
        assert_eq!(
            announced(&mut core, 2, Some(ELECTION), later),
            expected,
            "{on}"
        );
        // The answer from the cache.
        let cached = announced(&mut core, 3, None, later + Duration::from_secs(5));
        assert_eq!(cached, [], "{on}");
    }
}

// The mayor of the old answer can be out of office.
#[test]
fn an_answer_older_than_5_minutes_does_not_count_after_a_failed_read() {
    for (label, failure) in failures() {
        let (mut core, start) = settled_core();
        let at = |seconds| start + Duration::from_secs(seconds);
        core.handle(asked(1), start);
        let first = core.handle(fetched(Fetch::Election, ELECTION), start);
        assert_eq!(answers(&mut core, first, start), [gc(PAUL_LINE)], "{label}");
        let again = core.handle(asked(2), at(300));
        assert_eq!(fetches(&again), [&Fetch::Election], "{label}");
        let failed = core.handle(failure, at(300));
        assert_eq!(answers(&mut core, failed, at(300)), [gc(FAILED)], "{label}");
        let paused = core.handle(asked(3), at(330));
        assert_eq!(fetches(&paused), [] as [&Fetch; 0], "{label}");
        assert_eq!(answers(&mut core, paused, at(330)), [gc(FAILED)], "{label}");
    }
}

#[test]
fn an_answer_within_5_minutes_still_counts_after_a_failed_read_of_the_news() {
    for (label, failure) in failures() {
        let (mut core, start) = settled_core_with(settings().with_new_mayor(true));
        let at = |seconds| start + Duration::from_secs(seconds);
        core.handle(Event::Tick, start);
        core.handle(answered(Fetch::Election, 503, "<html>"), start);
        let first = core.handle(asked(1), at(200));
        assert_eq!(fetches(&first), [&Fetch::Election], "{label}");
        let first = core.handle(fetched(Fetch::Election, ELECTION), at(200));
        assert_eq!(
            answers(&mut core, first, at(200)),
            [gc(PAUL_LINE)],
            "{label}"
        );
        let news = core.handle(Event::Tick, at(300));
        assert_eq!(fetches(&news), [&Fetch::Election], "{label}");
        core.handle(failure, at(300));
        let cached = core.handle(asked(2), at(330));
        assert_eq!(fetches(&cached), [] as [&Fetch; 0], "{label}");
        assert_eq!(
            answers(&mut core, cached, at(330)),
            [gc(PAUL_LINE)],
            "{label}"
        );
    }
}
