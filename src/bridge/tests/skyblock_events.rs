use super::*;

// The start of each festival after 2026-12-22, in Unix seconds. SkyBlock year 533 started at
// 1797760500, and a SkyBlock day takes 1200 seconds. Autumn 29 comes 245 days after the start of
// the year, Late Winter 24 comes 364 days after it, and Early Autumn 1 comes 186 days after it.
const SPOOKY_FESTIVAL: u64 = 1_798_054_500;
const SEASON_OF_JERRY: u64 = 1_798_197_300;
const FISHING_FESTIVAL: u64 = 1_797_983_700;

// captured: the election endpoint on 2026-12-22, with Paul as the mayor, Diana as the minister,
// and no open election.
pub(super) const ELECTION: &str = include_str!("fixtures/hypixel_election.json");

// captured: the election endpoint on 2026-02-17, with Jerry as the mayor, no minister, and an
// open election.
pub(super) const OPEN_ELECTION: &str = include_str!("fixtures/hypixel_election_open.json");

// The capture with a perk renamed to Marina's festival perk, as the past elections name it.
fn renamed(perk: &str, marker: &str) -> String {
    let (before, after) = ELECTION.split_once(marker).unwrap();
    let renamed = after.replacen(perk, "Fishing Festival", 1);
    assert_ne!(renamed, after);
    format!("{before}{marker}{renamed}")
}

fn with_festival_perk() -> String {
    renamed("EZPZ", "\"mayor\"")
}

fn minister_with_perk() -> String {
    renamed("Mythological Ritual", "\"minister\"")
}

fn loser_with_perk() -> String {
    renamed("Double Trouble", "\"candidates\"")
}

// The capture of the open election as it read before voting started.
pub(super) fn before_voting() -> String {
    let mut json: serde_json::Value = serde_json::from_str(OPEN_ELECTION).unwrap();
    json.as_object_mut().unwrap().remove("current").unwrap();
    json.to_string()
}

fn all_events() -> Settings {
    settings()
        .with_new_mayor(true)
        .with_election_opens(true)
        .with_fishing_festival(true)
        .with_spooky_festival(true)
        .with_season_of_jerry(true)
}

// The core is settled this many seconds before the time.
const AHEAD: Duration = Duration::from_secs(60);

pub(super) fn core_before(settings: Settings, time: u64) -> (Core, Instant) {
    // settled_core_with settles 3 seconds after the wall clock of the settings.
    let wall_start = unix_time(time) - AHEAD - Duration::from_secs(3);
    settled_core_with(settings.with_wall_start(wall_start))
}

fn card(section: &str) -> Action {
    card_of(&[section])
}

pub(super) fn card_of(sections: &[&str]) -> Action {
    Action::PostCard {
        channel: GUILD_CHANNEL,
        card: Card {
            footnote: None,
            spaced: false,
            undivided_buttons: false,
            color: Some(GREEN),
            head: None,
            waits: None,
            sections: sections.iter().map(|section| (*section).into()).collect(),
            buttons: Vec::new(),
        },
    }
}

pub(super) fn voting(sections: &[&str]) -> Action {
    let mut action = card_of(sections);
    if let Action::PostCard { card, .. } = &mut action {
        card.spaced = true;
    }
    action
}

fn election_reads(actions: &[Action]) -> usize {
    (actions.iter())
        .filter(|action| **action == Action::Fetch(Fetch::Election))
        .count()
}

// The posts and the lines in guild chat of the actions and of a tick each minute until the end.
fn news_until(core: &mut Core, actions: Vec<Action>, from: Instant, end: Instant) -> Vec<Action> {
    let mut seen = Vec::new();
    let mut now = from;
    let mut actions = actions;
    loop {
        seen.extend(actions.into_iter().filter(|action| {
            matches!(action, Action::PostCard { .. })
                || matches!(action, Action::SendInGame(line) if line.starts_with("gc "))
        }));
        if now >= end {
            return seen;
        }
        now += Duration::from_secs(60);
        actions = core.handle(Event::Tick, now);
    }
}

const FOUR_DAYS: Duration = Duration::from_secs(4 * 1200);

#[test]
fn a_festival_posts_once_when_it_starts() {
    for (settings, start, section, text) in [
        (
            settings().with_spooky_festival(true),
            SPOOKY_FESTIVAL,
            "### 🎃 Spooky Festival has started\nIt ends at <t:1798058100:t>, <t:1798058100:R>.",
            "The Spooky Festival has started. It lasts 1h.",
        ),
        (
            settings().with_season_of_jerry(true),
            SEASON_OF_JERRY,
            "### 🎁 Season of Jerry has started\nIt ends at <t:1798200900:t>, <t:1798200900:R>.",
            "The Season of Jerry has started. It lasts 1h.",
        ),
    ] {
        let (mut core, now) = core_before(settings, start);
        let start = now + AHEAD;
        let before = core.handle(Event::Tick, start - Duration::from_secs(1));
        assert_eq!(sends(before), [], "{text}");
        let actions = core.handle(Event::Tick, start);
        assert_eq!(
            news_until(&mut core, actions, start, start + FOUR_DAYS),
            [card(section), gc(text)],
            "{text}"
        );
    }
}

#[test]
fn a_restart_during_a_festival_posts_nothing_again() {
    for start in [SPOOKY_FESTIVAL, SEASON_OF_JERRY, FISHING_FESTIVAL] {
        let mut core = core_from(all_events().with_wall_start(unix_time(start + 10)));
        let now = Instant::now();
        let mut actions = core.handle(Event::Connected(Side::Discord), now);
        actions.extend(core.handle(fetched(Fetch::Election, &with_festival_perk()), now));
        assert_eq!(
            news_until(&mut core, actions, now, now + FOUR_DAYS),
            [],
            "{start}"
        );
    }
}

#[test]
fn the_fishing_festival_posts_once_while_the_mayor_or_the_minister_has_the_perk() {
    for (from, body) in [
        ("mayor", with_festival_perk()),
        ("minister", minister_with_perk()),
    ] {
        let (mut core, now) = core_before(settings().with_fishing_festival(true), FISHING_FESTIVAL);
        let start = now + AHEAD;
        assert_eq!(
            election_reads(&core.handle(Event::Tick, start - Duration::from_secs(1))),
            0,
            "{from}"
        );
        let actions = core.handle(Event::Tick, start);
        assert_eq!(election_reads(&actions), 1, "{from}");
        assert_eq!(news_until(&mut core, actions, start, start), [], "{from}");
        let actions = core.handle(fetched(Fetch::Election, &body), start);
        assert_eq!(
            news_until(&mut core, actions, start, start + FOUR_DAYS),
            [
                card(
                    "### 🎣 Fishing Festival has started\nIt ends at <t:1797987300:t>, <t:1797987300:R>."
                ),
                gc("The Fishing Festival has started. It lasts 1h."),
            ],
            "{from}"
        );
    }
}

#[test]
fn no_fishing_festival_posts_without_the_perk_or_after_a_failed_read() {
    for (label, answer) in [
        ("no perk", fetched(Fetch::Election, ELECTION)),
        (
            "only a losing candidate has it",
            fetched(Fetch::Election, &loser_with_perk()),
        ),
        (
            "timeout",
            Event::Fetched(Fetched {
                fetch: Fetch::Election,
                result: Err("timed out".into()),
            }),
        ),
        (
            "error",
            fetched_with_limit(Fetch::Election, 503, "<html>", None),
        ),
        ("unreadable", fetched(Fetch::Election, "{}")),
    ] {
        let (mut core, now) = core_before(settings().with_fishing_festival(true), FISHING_FESTIVAL);
        let start = now + AHEAD;
        assert_eq!(
            election_reads(&core.handle(Event::Tick, start)),
            1,
            "{label}"
        );
        let mut actions = core.handle(answer, start);
        // A later answer brings no festival that the read at its start did not confirm.
        actions.extend(core.handle(fetched(Fetch::Election, &with_festival_perk()), start));
        assert_eq!(
            news_until(&mut core, actions, start, start + FOUR_DAYS),
            [],
            "{label}"
        );
    }
}

#[test]
fn the_news_page_has_a_switch_for_each_skyblock_event_and_all_start_off() {
    let (mut core, now) = settled_core();
    let opened = core.handle(
        super::panel::member_press("open:news", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    let panel = super::panel::panel_of(&opened);
    let switch = |label: &str, key: &str| PanelButton {
        id: format!("cfg:{}:toggle:{key}", super::panel::PANEL),
        label: label.into(),
        style: Style::Secondary,
        disabled: false,
    };
    let expected = [
        Block::Text("### SkyBlock events\nPosts each one when it starts.".into()),
        Block::Buttons(vec![
            switch("New mayor: off", "hypixel_news.new_mayor"),
            switch("Election: off", "hypixel_news.election_opens"),
            switch("Fishing Festival: off", "hypixel_news.fishing_festival"),
            switch("Spooky Festival: off", "hypixel_news.spooky_festival"),
            switch("Season of Jerry: off", "hypixel_news.season_of_jerry"),
        ]),
    ];
    assert!(
        panel.blocks.windows(2).any(|blocks| blocks == expected),
        "{panel:?}"
    );
}

#[test]
fn the_chat_page_says_how_many_skyblock_events_are_on() {
    let (mut core, now) = settled_core_with(
        settings()
            .with_hypixel_status(true)
            .with_patch_notes(true)
            .with_new_mayor(true)
            .with_season_of_jerry(true),
    );
    let opened = core.handle(
        super::panel::member_press("open:chat_topic", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    let panel = super::panel::panel_of(&opened);
    let summary =
        "Hypixel status on · SkyBlock updates off · Patch notes on · 2 of 5 SkyBlock events on";
    assert!(
        (panel.blocks.iter())
            .any(|block| matches!(block, Block::Section { text, .. } if text.contains(summary))),
        "{panel:?}"
    );
}

pub(super) fn posted(core: &mut Core, body: &str, now: Instant) -> Vec<Action> {
    let actions = core.handle(fetched(Fetch::Election, body), now);
    news_until(core, actions, now, now + Duration::from_secs(120))
}

#[test]
fn a_new_mayor_posts_once_with_the_perks_and_the_minister() {
    let (mut core, now) = core_before(settings().with_new_mayor(true), SPOOKY_FESTIVAL);
    let before = ELECTION.replace(r#""year": 532"#, r#""year": 531"#);
    assert_ne!(before, ELECTION);
    // The first read after a start only shows who is mayor.
    assert_eq!(posted(&mut core, &before, now), []);
    let failed = fetched_with_limit(Fetch::Election, 503, "<html>", None);
    assert_eq!(without_saves(core.handle(failed, now)), []);
    let news = [
        card_of(&[
            "### Paul is the new mayor\n**Marauder** · Dungeon reward chests are 20% cheaper.\n**EZPZ** · Gain 10 bonus score on dungeon runs.\n**Benediction** · Blessings are 25% stronger.",
            "### Diana is the minister\n**Mythological Ritual** · Minister Diana will sell the Griffin Pet, which lets you find Mythological Creatures and tons of unique items.",
        ]),
        // Hypixel's chat changes a line with "ez", so the game line has an underscore.
        gc(
            "Paul is the new mayor with Marauder, EZP_Z, and Benediction. Diana is the minister with Mythological Ritual.",
        ),
    ];
    assert_eq!(posted(&mut core, ELECTION, now), news);
    assert_eq!(posted(&mut core, ELECTION, now), []);
    // One of Hypixel's servers can still give the answer from before.
    assert_eq!(posted(&mut core, &before, now), []);
    assert_eq!(posted(&mut core, ELECTION, now), []);
}

#[test]
fn a_mayor_without_a_minister_posts_alone() {
    let (mut core, now) = core_before(settings().with_new_mayor(true), SPOOKY_FESTIVAL);
    let before = OPEN_ELECTION.replace(r#""year": 472"#, r#""year": 471"#);
    assert_ne!(before, OPEN_ELECTION);
    assert_eq!(posted(&mut core, &before, now), []);
    assert_eq!(
        posted(&mut core, OPEN_ELECTION, now),
        [
            card(
                "### Jerry is the new mayor\n**Perkpocalypse** · Activates all perks of another mayor every 18 SkyBlock days (6 hours).\n**Statspocalypse** · Increases all Combat and Miscellaneous stats by 10%.\n**Jerrypocalypse** · Reveal hidden Jerries from logging, farming, mining and killing mobs.",
            ),
            gc("Jerry is the new mayor with Perkpocalypse, Statspocalypse, and Jerrypocalypse.",),
        ]
    );
}

#[test]
fn an_election_posts_once_when_voting_starts() {
    let (mut core, now) = core_before(settings().with_election_opens(true), SPOOKY_FESTIVAL);
    assert_eq!(posted(&mut core, &before_voting(), now), []);
    let mut empty: serde_json::Value = serde_json::from_str(OPEN_ELECTION).unwrap();
    empty["current"]["candidates"] = serde_json::json!([]);
    assert_eq!(posted(&mut core, &empty.to_string(), now), []);
    assert_eq!(
        posted(&mut core, OPEN_ELECTION, now),
        [
            voting(&[
                "### The mayor election has started",
                "**Diana** · Sharing is Caring",
                "**Aatrox** · Slayer XP Buff, Pathfinder",
                "**Marina** · Luck of the Sea 2.0",
                "**Cole** · Prospection, Mining XP Buff, Mining Fiesta, Molten Forge",
                "**Diaz** · Stock Exchange, Volume Trading",
                "-# Voting ends <t:1798312500:f>, <t:1798312500:R>",
            ]),
            gc(
                "Voting for the next mayor is open. The candidates are Diana, Aatrox, Marina, Cole, and Diaz.",
            ),
        ]
    );
    assert_eq!(posted(&mut core, OPEN_ELECTION, now), []);
    // One of Hypixel's servers can still give the answer from before.
    assert_eq!(posted(&mut core, &before_voting(), now), []);
    assert_eq!(posted(&mut core, OPEN_ELECTION, now), []);
}

#[test]
fn an_election_that_is_open_at_the_first_read_does_not_post() {
    let (mut core, now) = core_before(settings().with_election_opens(true), SPOOKY_FESTIVAL);
    assert_eq!(posted(&mut core, OPEN_ELECTION, now), []);
    assert_eq!(posted(&mut core, OPEN_ELECTION, now), []);
}

#[test]
fn a_mayor_elected_while_the_switch_was_off_does_not_post() {
    let (mut core, now) = core_before(settings().with_new_mayor(true), SPOOKY_FESTIVAL);
    let before = ELECTION.replace(r#""year": 532"#, r#""year": 531"#);
    assert_eq!(posted(&mut core, &before, now), []);
    core.handle(
        super::panel::member_press("open:news", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    for interaction in ["b1", "b2"] {
        let press = super::panel::panel_press("toggle:hypixel_news.new_mayor", &[], interaction);
        core.handle(press, now);
    }
    assert_eq!(posted(&mut core, ELECTION, now), []);
}

#[test]
fn the_election_data_is_read_every_5_minutes_only_while_a_switch_needs_it() {
    for (label, settings, expected) in [
        ("none", settings(), 0),
        ("new mayor", settings().with_new_mayor(true), 1),
        ("election", settings().with_election_opens(true), 1),
        (
            "both",
            settings().with_new_mayor(true).with_election_opens(true),
            1,
        ),
        (
            "festivals",
            settings()
                .with_fishing_festival(true)
                .with_spooky_festival(true)
                .with_season_of_jerry(true),
            0,
        ),
    ] {
        let mut core = core_from(settings.with_wall_start(unix_time(SPOOKY_FESTIVAL)));
        let start = Instant::now();
        assert_eq!(
            election_reads(&core.handle(Event::Tick, start)),
            expected,
            "{label}"
        );
        core.handle(fetched(Fetch::Election, ELECTION), start);
        let early = core.handle(Event::Tick, start + Duration::from_secs(299));
        assert_eq!(election_reads(&early), 0, "{label}");
        let due = core.handle(Event::Tick, start + Duration::from_secs(300));
        assert_eq!(election_reads(&due), expected, "{label}");
    }
}

// A year has 12 Fishing Festivals, one Spooky Festival, and one Season of Jerry.
#[test]
fn a_whole_year_posts_each_festival_and_nothing_while_all_switches_are_off() {
    let festivals = settings()
        .with_fishing_festival(true)
        .with_spooky_festival(true)
        .with_season_of_jerry(true);
    for (settings, reads, posts) in [(settings(), 0, 0), (festivals, 12, 14)] {
        let (mut core, mut now) = core_before(settings, 1_797_760_500);
        let mut read = 0;
        let mut posted = 0;
        for _ in 0..372 {
            now += Duration::from_secs(1200);
            let mut actions = core.handle(Event::Tick, now);
            if election_reads(&actions) > 0 {
                read += 1;
                actions.extend(core.handle(fetched(Fetch::Election, &with_festival_perk()), now));
            }
            posted += (actions.iter())
                .filter(|action| matches!(action, Action::PostCard { card, .. } if card.sections[0].contains("has started")))
                .count();
        }
        assert_eq!((read, posted), (reads, posts));
    }
}
