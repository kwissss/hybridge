use super::lookups::{answered, deferred, edited, fetches};
use super::skyblock_events::{ELECTION, OPEN_ELECTION};
use super::*;

const PAUL: &str = "### Paul is the mayor\n**Marauder** · Dungeon reward chests are 20% cheaper.\n**EZPZ** · Gain 10 bonus score on dungeon runs.\n**Benediction** · Blessings are 25% stronger.\n### Diana is the minister\n**Mythological Ritual** · Minister Diana will sell the Griffin Pet, which lets you find Mythological Creatures and tons of unique items.";
// Hypixel's chat changes a line with "ez", so the game line has an underscore.
const PAUL_LINE: &str =
    "Mayor Paul with Marauder, EZP_Z and Benediction, minister Diana with Mythological Ritual.";
const JERRY: &str = "### Jerry is the mayor\n**Perkpocalypse** · Activates all perks of another mayor every 18 SkyBlock days (6 hours).\n**Statspocalypse** · Increases all Combat and Miscellaneous stats by 10%.\n**Jerrypocalypse** · Reveal hidden Jerries from logging, farming, mining and killing mobs.";
const JERRY_LINE: &str = "Mayor Jerry with Perkpocalypse, Statspocalypse and Jerrypocalypse.";
const VOTING: &str = "### Voting for the next mayor is open\n**Diana** · Sharing is Caring\n**Aatrox** · Slayer XP Buff, Pathfinder\n**Marina** · Luck of the Sea 2.0\n**Cole** · Prospection, Mining XP Buff, Mining Fiesta, Molten Forge\n**Diaz** · Stock Exchange, Volume Trading";
const FAILED: &str = "The Hypixel API is not available. Try again later.";

fn typed(command: &str) -> Event {
    line(&format!("Guild > [VIP] Steve [Member]: {command}"))
}

// Each user has a cooldown of their own.
fn asked(user: u64) -> Event {
    slash("mayor", user, &format!("t{user}"))
}

fn read() -> Action {
    Action::Fetch(Fetch::Election)
}

fn mayor_card(sections: &[&str]) -> Card {
    let sections = sections.iter().map(|&section| section.into()).collect();
    Card::new(GREEN, None, sections, Vec::new())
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
    for (body, text, sections) in [
        (ELECTION, PAUL_LINE, vec![PAUL]),
        (OPEN_ELECTION, JERRY_LINE, vec![JERRY, VOTING]),
    ] {
        let (mut core, now) = settled_core_with((settings().with_lookups(false), knows_steve()));
        assert_eq!(fetches(core.handle(typed("!mayor"), now)), [read()]);
        let actions = core.handle(fetched(Fetch::Election, body), now);
        assert_eq!(sends_over_time(&mut core, actions, now), [gc(text)]);

        let (mut core, now) = settled_core_with(settings().with_lookups(false));
        assert_eq!(core.handle(asked(7), now), [deferred("t7"), read()]);
        assert_eq!(
            core.handle(fetched(Fetch::Election, body), now),
            [edited("t7", mayor_card(&sections))]
        );
    }
}

#[test]
fn mayor_says_when_hypixel_does_not_answer() {
    for (label, failure) in failures() {
        let (mut core, now) = settled_core_with(knows_steve());
        core.handle(typed("!mayor"), now);
        core.handle(asked(7), now);
        let actions = core.handle(failure, now);
        assert!(
            actions.contains(&edited("t7", answer("Mayor", FAILED, RED))),
            "{label}: {actions:?}"
        );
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
            "Mayor Finnegan with Luck of the Sea 2.0, Sharing is Caring, Blooming Business, A Time for Giving and SLASHED Pricing, minister Diana with Mythological Ritual."
        )]
    );
}

fn paul_answers(user: u64) -> Action {
    reply(&format!("t{user}"), mayor_card(&[PAUL]), false)
}

#[test]
fn an_answer_counts_for_5_minutes() {
    let (mut core, start) = settled_core();
    let at = |seconds| start + Duration::from_secs(seconds);
    assert_eq!(core.handle(asked(1), start), [deferred("t1"), read()]);
    // The read in flight answers both.
    assert_eq!(core.handle(asked(2), start), [deferred("t2")]);
    assert_eq!(
        core.handle(fetched(Fetch::Election, ELECTION), at(1)),
        [
            edited("t1", mayor_card(&[PAUL])),
            edited("t2", mayor_card(&[PAUL])),
        ]
    );
    assert_eq!(
        without_saves(core.handle(asked(3), at(300))),
        [paul_answers(3)]
    );
    assert_eq!(core.handle(asked(4), at(301)), [deferred("t4"), read()]);
}

#[test]
fn a_failed_read_pauses_the_next_one_for_60_seconds() {
    for (label, failure) in failures() {
        let (mut core, start) = settled_core();
        let at = |seconds| start + Duration::from_secs(seconds);
        core.handle(asked(1), start);
        core.handle(failure, at(1));
        assert_eq!(
            core.handle(asked(2), at(60)),
            [reply("t2", answer("Mayor", FAILED, RED), false)],
            "{label}"
        );
        assert_eq!(
            core.handle(asked(3), at(61)),
            [deferred("t3"), read()],
            "{label}"
        );
        core.handle(fetched(Fetch::Election, ELECTION), at(61));
        assert_eq!(core.handle(asked(4), at(62)), [paul_answers(4)], "{label}");
    }
}

#[test]
fn each_member_waits_10_seconds_between_two_answers() {
    let (mut core, start) = settled_core();
    core.handle(asked(7), start);
    core.handle(fetched(Fetch::Election, ELECTION), start);
    let refused = answer(
        "Mayor",
        "Wait a few seconds before you use /mayor again.",
        RED,
    );
    assert_eq!(
        core.handle(asked(7), start + Duration::from_secs(9)),
        [reply("t7", refused, true)]
    );
    assert_eq!(
        core.handle(asked(7), start + Duration::from_secs(10)),
        [paul_answers(7)]
    );
}

fn year_before() -> String {
    let before = ELECTION.replace(r#""year": 532"#, r#""year": 531"#);
    assert_ne!(before, ELECTION);
    before
}

// The posts and the lines in the game after a command, with or without the read that it needs.
fn announced(core: &mut Core, user: u64, body: Option<&str>, now: Instant) -> Vec<Action> {
    let mut actions = core.handle(asked(user), now);
    assert_eq!(actions.contains(&read()), body.is_some(), "{actions:?}");
    if let Some(body) = body {
        actions.extend(core.handle(fetched(Fetch::Election, body), now));
    }
    let (mut seen, rest): (Vec<Action>, Vec<Action>) =
        (actions.into_iter()).partition(|action| matches!(action, Action::PostCard { .. }));
    seen.extend(sends_over_time(core, rest, now));
    seen
}

#[test]
fn a_read_for_the_command_announces_a_new_mayor_only_while_the_news_is_on() {
    let news = [
        card_to(
            GUILD_CHANNEL,
            mayor_card(&[&PAUL.replace("is the mayor", "is the new mayor")]),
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
