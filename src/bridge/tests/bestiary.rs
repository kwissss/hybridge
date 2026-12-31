// The kills and the deaths of one family of the bestiary.
use super::fun::steve_types;
use super::live_answers::told;
use super::lookups::{prefix_from, uuid};
use super::skyblock_lookups::{
    HYPIXEL_EMPTY_PROFILE, HYPIXEL_MEMBER_PROFILES, MOJANG_POLARBLUNK, apple_with, matches,
};
use super::*;
use crate::api::price_tables;

// Written by hand in the format of the table, with a few of its families.
const BESTIARY: &str = include_str!("fixtures/bestiary.json");

// The patterns from formats_default.json of shrimple-guild/pridge at commit 480d447.
pub(super) const PRIDGE_NO_DEATHS: &str = r"^(.+) data for (.+) \((.+)\) k\/d \(kdr\): (.+)\/0$";
pub(super) const PRIDGE_NO_KILLS: &str = r"^(.+) data for (.+) \((.+)\) k\/d \(kdr\): 0\/(.+)$";
pub(super) const PRIDGE_BOTH: &str = r"^(.+) data for (.+) \((.+)\): (.+)\/(.+) \((.+)\)$";

pub(super) const UNKNOWN: &str = "No family or area has that name. Check the spelling.";
const MILESTONE: &str = "PolarBlunk (Apple) bestiary milestone 371, counting claimed rewards";

type Counts<'a> = &'a [(&'a str, u64)];

// PolarBlunk's Apple profile with these kills and deaths by mob ID.
pub(super) fn profile(kills: Counts, deaths: Counts) -> String {
    let counts = |counts: Counts| -> serde_json::Value {
        (counts.iter())
            .map(|(mob, count)| (mob.to_string(), (*count).into()))
            .collect::<serde_json::Map<_, _>>()
            .into()
    };
    apple_with(|member| {
        member["bestiary"]["kills"] = counts(kills);
        member["bestiary"]["deaths"] = counts(deaths);
    })
}

// The table as the API adapter gives it to the core.
pub(super) fn families() -> Event {
    let table = price_tables::table(&Fetch::BestiaryFamilies, BESTIARY).expect("a table");
    fetched(Fetch::BestiaryFamilies, &table)
}

// The event, and then an answer to each request that follows from it. The requests come back too.
pub(super) fn answered(
    core: &mut Core,
    event: Event,
    now: Instant,
    profiles: &str,
    table: impl Fn() -> Event,
) -> (Vec<Action>, Vec<Fetch>) {
    let mut actions = core.handle(event, now);
    let mut requests: Vec<Fetch> = Vec::new();
    loop {
        let mut fetches = (actions.iter()).filter_map(|action| match action {
            Action::Fetch(fetch) => Some(fetch),
            _ => None,
        });
        let Some(fetch) = fetches.nth(requests.len()).cloned() else {
            return (actions, requests);
        };
        requests.push(fetch.clone());
        let answer = match &fetch {
            Fetch::UuidOfName(name) if name == "polarblunk" => fetched(fetch, MOJANG_POLARBLUNK),
            Fetch::UuidOfName(name) => no_player(name),
            Fetch::Profiles(_) => fetched(fetch, profiles),
            Fetch::BestiaryFamilies | Fetch::Collections | Fetch::ItemNames => table(),
            fetch => panic!("{fetch:?}"),
        };
        actions.extend(core.handle(answer, now));
    }
}

// The line in the game and the text in the bridge channel for one command.
pub(super) fn shown(event: Event, profiles: &str) -> (String, String) {
    let (mut core, now) = settled_core_with(knows_steve());
    let (actions, _) = answered(&mut core, event, now, profiles, families);
    let (line, post) = told(shown_over_time(&mut core, actions, now));
    (line.strip_prefix("gc ").expect(&line).into(), post)
}

fn game_line(command: &str, profiles: &str) -> String {
    shown(steve_types(command), profiles).0
}

#[test]
fn a_family_shows_its_kills_deaths_and_kdr_in_the_shape_of_pridge() {
    let start = "Wiki Tiki data for PolarBlunk (Apple) k/d (kdr): ";
    for (kills, deaths, score, pattern) in [
        (211, 22, "211/22 (9.59)", PRIDGE_BOTH),
        (12_345, 2, "12345/2 (6172.50)", PRIDGE_BOTH),
        (12_345, 0, "12345/0", PRIDGE_NO_DEATHS),
        (0, 22, "0/22", PRIDGE_NO_KILLS),
    ] {
        let profiles = profile(&[("wiki_tiki_400", kills)], &[("wiki_tiki_400", deaths)]);
        for event in [
            steve_types("!be PolarBlunk wiki tiki"),
            prefix_from(7, "!be PolarBlunk wiki tiki"),
        ] {
            let (line, _) = shown(event, &profiles);
            assert_eq!(line, format!("{start}{score}"));
            assert!(matches(pattern, &line), "{line}");
        }
    }
}

#[test]
fn a_family_without_a_kill_or_a_death_has_no_numbers() {
    let expected = "PolarBlunk (Apple) has no Wiki Tiki kills or deaths.";
    for profiles in [HYPIXEL_MEMBER_PROFILES.into(), profile(&[], &[])] {
        assert_eq!(game_line("!be PolarBlunk wiki tiki", &profiles), expected);
    }
}

#[test]
fn a_family_counts_all_its_mobs() {
    let profiles = profile(
        &[
            ("sneaky_tiki_71", 30),
            ("shrieky_tiki_71", 20),
            ("cheeky_tiki_71", 1),
            ("wiki_tiki_400", 211),
        ],
        &[("shrieky_tiki_71", 3), ("cheeky_tiki_71", 1)],
    );
    assert_eq!(
        game_line("!be PolarBlunk tiki", &profiles),
        "Tiki data for PolarBlunk (Apple) k/d (kdr): 51/4 (12.75)"
    );
}

#[test]
fn a_family_needs_only_the_starts_of_its_words_and_takes_a_small_typo() {
    let profiles = profile(&[("old_blaze_110", 3), ("wiki_tiki_400", 4)], &[]);
    for (typed, name) in [
        ("millennia-aged blaze", "Millennia-Aged Blaze"),
        ("MILL BLA", "Millennia-Aged Blaze"),
        ("wiki tkii", "Wiki Tiki"),
        ("wiki tiki ....", "Wiki Tiki"),
    ] {
        let line = game_line(&format!("!be PolarBlunk {typed}"), &profiles);
        assert!(line.starts_with(&format!("{name} data for ")), "{line}");
    }
}

#[test]
fn a_text_without_a_family_or_an_area_does_not_come_back() {
    // The short names of items do not count.
    for typed in ["xyzzy plugh", "x7f", "edrag"] {
        let command = format!("!be PolarBlunk {typed}");
        assert_eq!(game_line(&command, HYPIXEL_MEMBER_PROFILES), UNKNOWN);
    }
}

#[test]
fn the_first_word_is_always_the_player() {
    let (mut core, now) = settled_core_with(knows_steve());
    let command = steve_types("!be wiki tiki");
    let (actions, requests) = answered(&mut core, command, now, "", families);
    assert_eq!(requests, [Fetch::BestiaryFamilies, uuid("wiki")]);
    let (line, _) = told(shown_over_time(&mut core, actions, now));
    assert!(line.contains("wiki"), "{line}");
}

#[test]
fn without_a_family_the_answer_is_the_milestone() {
    let (mut core, now) = settled_core_with(knows_steve());
    let command = steve_types("!be PolarBlunk");
    let (actions, requests) = answered(&mut core, command, now, HYPIXEL_MEMBER_PROFILES, families);
    let [table, name] = [Fetch::BestiaryFamilies, uuid("polarblunk")];
    assert_eq!(requests, [table, name, Fetch::Profiles(POLARBLUNK)]);
    let (line, _) = told(shown_over_time(&mut core, actions, now));
    assert_eq!(line, format!("gc {MILESTONE}"));

    // Steve himself, without a name.
    let (mut core, now) = settled_core_with(knows_steve());
    let own = HYPIXEL_EMPTY_PROFILE.replace(POLARBLUNK.as_str(), STEVE.as_str());
    let (actions, requests) = answered(&mut core, steve_types("!be"), now, &own, families);
    assert_eq!(requests, [Fetch::BestiaryFamilies, Fetch::Profiles(STEVE)]);
    let (line, _) = told(shown_over_time(&mut core, actions, now));
    assert_eq!(
        line,
        "gc Steve (Cucumber) has claimed no bestiary milestone."
    );
}

#[test]
fn the_bridge_channel_also_shows_the_tier_and_the_kills_for_the_next_one() {
    let start = "for **PolarBlunk** (Apple) k/d (kdr): ";
    for (typed, mob, kills, deaths, expected) in [
        (
            "atoll croaker",
            "atoll_croaker_45",
            120,
            2,
            format!(
                "Atoll Croaker data {start}**120/2** (**60.00**)\n-# Tier 10 of 15, 30 kills to tier 11"
            ),
        ),
        (
            "smoldering blaze",
            "smoldering_blaze_95",
            1_999,
            0,
            format!("Smoldering Blaze data {start}**1999/0**\n-# Tier 12 of 20, 1 kill to tier 13"),
        ),
        (
            "smoldering blaze",
            "smoldering_blaze_95",
            8_600,
            0,
            format!(
                "Smoldering Blaze data {start}**8600/0**\n-# Tier 19 of 20, 1,400 kills to tier 20"
            ),
        ),
        // The bracket goes on after the cap of the family.
        (
            "wiki tiki",
            "wiki_tiki_400",
            211,
            22,
            format!("Wiki Tiki data {start}**211/22** (**9.59**)\n-# Tier 15 of 15"),
        ),
        // Its bracket comes from the list of its type. The common one would give tier 5 of 6.
        (
            "tiki",
            "cheeky_tiki_71",
            51,
            0,
            format!("Tiki data {start}**51/0**\n-# Tier 6 of 10, 4 kills to tier 7"),
        ),
        (
            "wiki tiki",
            "wiki_tiki_400",
            0,
            22,
            format!("Wiki Tiki data {start}**0/22**\n-# Tier 0 of 15, 1 kill to tier 1"),
        ),
        (
            "wiki tiki",
            "wiki_tiki_400",
            0,
            0,
            "PolarBlunk (Apple) has no Wiki Tiki kills or deaths.".into(),
        ),
    ] {
        let profiles = profile(&[(mob, kills)], &[(mob, deaths)]);
        let command = format!("!be PolarBlunk {typed}");
        for event in [steve_types(&command), prefix_from(7, &command)] {
            assert_eq!(shown(event, &profiles).1, expected);
        }
    }
}

#[test]
fn of_two_families_with_one_name_the_one_with_the_most_kills_counts() {
    for (typed, kills, deaths, expected) in [
        (
            "enderman",
            vec![("enderman_1", 5), ("enderman_45", 7), ("enderman_50", 1)],
            vec![("enderman_1", 9)],
            "Enderman (The End) data for PolarBlunk (Apple) k/d (kdr): 8/0",
        ),
        (
            "end",
            vec![("enderman_1", 5), ("enderman_2", 4), ("enderman_45", 7)],
            vec![("enderman_1", 9)],
            "Enderman (Private Island) data for PolarBlunk (Apple) k/d (kdr): 9/9 (1.00)",
        ),
        (
            "bat",
            vec![],
            vec![("dungeon_secret_bat_1", 2)],
            "Bat (Catacombs) data for PolarBlunk (Apple) k/d (kdr): 0/2",
        ),
        (
            "bat",
            vec![],
            vec![],
            "PolarBlunk (Apple) has no Bat kills or deaths.",
        ),
    ] {
        let profiles = profile(&kills, &deaths);
        let command = format!("!be PolarBlunk {typed}");
        assert_eq!(game_line(&command, &profiles), expected);
    }
}

#[test]
fn the_time_of_old_data_joins_the_small_text_of_the_answer() {
    let (mut core, now) = settled_core_with(knows_steve());
    let kills = profile(&[("atoll_croaker_45", 120)], &[("atoll_croaker_45", 2)]);
    let mut post = String::new();
    for at in [now, now + Duration::from_secs(300)] {
        let asks = steve_types("!be PolarBlunk atoll croaker");
        let (actions, _) = answered(&mut core, asks, at, &kills, families);
        post = told(shown_over_time(&mut core, actions, at)).1;
    }
    let end = "\n-# Tier 10 of 15, 30 kills to tier 11. Updated <t:1700000003:R>.";
    assert!(post.ends_with(end), "{post}");
}
