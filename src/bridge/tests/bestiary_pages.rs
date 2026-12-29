// The pages of an area of the bestiary, whose families do not all fit in one line.
use super::bestiary::{UNKNOWN, answered, families, profile, shown};
use super::bestiary_areas::PRIDGE_AREA;
use super::fun::steve_types;
use super::live_answers::{from_both, told};
use super::skyblock_lookups::matches;
use super::*;

// The name, the category, and the subcategory if it has one, of each family that the list of
// NotEnoughUpdates had on 2026-12-29.
const NAMES: &str = include_str!("fixtures/bestiary_names.json");

fn names() -> Vec<Vec<String>> {
    serde_json::from_str(NAMES).unwrap()
}

// The table with all these families, where each has one mob, named as the family.
fn all_families() -> Event {
    let rows = names().into_iter().map(|names| {
        let mobs = [names[0].clone()];
        (names[0].clone(), names[1..].to_vec(), mobs, [1])
    });
    let rows: Vec<_> = rows.collect();
    let table = serde_json::to_string(&rows).unwrap();
    fetched(Fetch::BestiaryFamilies, &table)
}

fn asked_with(
    settings: Settings,
    command: Event,
    profiles: &str,
    table: impl Fn() -> Event,
) -> (String, String) {
    let (mut core, now) = settled_core_with((settings, knows_steve()));
    let (actions, _) = answered(&mut core, command, now, profiles, table);
    let (line, post) = told(shown_over_time(&mut core, actions, now));
    (line.strip_prefix("gc ").expect(&line).into(), post)
}

// Nine families of the Crimson Isle, where five fit in the first line.
fn crimson_isle() -> String {
    let kills = [
        ("old_blaze_110", 9_000),
        ("flaming_spider_80", 8_000),
        ("magma_cube_rider_90", 7_000),
        ("charging_mushroom_cow_80", 600),
        ("kada_knight_90", 500),
        ("smoldering_blaze_95", 400),
        ("barbarian_duke_x_200", 30),
        ("blaze_25", 15),
        ("blaze_70", 5),
    ];
    let deaths = [
        ("old_blaze_110", 3),
        ("flaming_spider_80", 1),
        ("charging_mushroom_cow_80", 7),
        ("smoldering_blaze_95", 3),
        ("barbarian_duke_x_200", 40),
        ("magma_boss_500", 5),
    ];
    profile(&kills, &deaths)
}

#[test]
fn a_page_starts_with_the_first_family_that_the_page_before_left_out() {
    let expected = "Crimson Isle bestiary for PolarBlunk (Apple) k/d (kdr): Smoldering Blaze 400/3 \
         (133.33) Barbarian Duke X 30/40 (0.75) Blaze 20/0 Magma Boss 0/5 (0.00)";
    for typed in ["2", "2 ....", "2!", "02"] {
        for command in from_both(&format!("!be PolarBlunk crimson isle {typed}")) {
            let (line, post) = shown(command, &crimson_isle());
            assert_eq!(line, expected, "{typed}");
            assert_eq!(
                post,
                "Crimson Isle bestiary for **PolarBlunk** (Apple) k/d (kdr):\n\
                 Smoldering Blaze **400/3** (133.33)\n\
                 Barbarian Duke X **30/40** (0.75)\n\
                 Blaze **20/0**\n\
                 Magma Boss **0/5** (0.00)"
            );
        }
    }
    let first = shown(steve_types("!be PolarBlunk crimson isle"), &crimson_isle());
    let named = shown(
        steve_types("!be PolarBlunk crimson isle 1"),
        &crimson_isle(),
    );
    assert_eq!(named, first);
}

// Discord would read two of these signs around a text as italics.
#[test]
fn the_command_for_the_next_page_has_the_prefix_from_the_settings_as_typed() {
    let settings = settings().with_command_prefix("_".into());
    let command = steve_types("_be PolarBlunk crimson");
    let (_, post) = asked_with(settings, command, &crimson_isle(), families);
    let end = "\n-# \\_be PolarBlunk crimson isle 2 shows more, 4 families left";
    assert!(post.ends_with(end), "{post}");
}

// The kills and the deaths of the 35 families of the Catacombs, from the highest kills on. The
// last three have only deaths, and then the order of the list counts.
fn catacombs() -> (String, Vec<(u64, u64)>) {
    let names: Vec<String> = (names().into_iter())
        .filter(|names| names.last().unwrap() == "Catacombs")
        .map(|names| names[0].clone())
        .collect();
    assert_eq!(names.len(), 35);
    let count = |index: usize| match index {
        0..32 => (12_345 - 300 * index as u64, index as u64 % 3),
        _ => (0, index as u64),
    };
    let counts: Vec<(u64, u64)> = (0..35).map(count).collect();
    // The families with kills are the last ones of the list, in the other direction.
    let mut order: Vec<&String> = names[3..].iter().rev().collect();
    order.extend(&names[..3]);
    let of = |count: fn(&(u64, u64)) -> u64| -> Vec<(&str, u64)> {
        (order.iter().zip(&counts))
            .map(|(name, counts)| (name.as_str(), count(counts)))
            .collect()
    };
    let profile = profile(&of(|(kills, _)| *kills), &of(|(_, deaths)| *deaths));
    (profile, counts)
}

#[test]
fn the_pages_of_an_area_show_each_family_once_in_order_also_with_filtered_words() {
    let (profile, counts) = catacombs();
    let pattern = regex::Regex::new(r" (\d+)/(\d+)").unwrap();
    for filtered in [&[][..], &["skeleton", "zombie", "undead"]] {
        let words = filtered.iter().map(|word| word.to_string()).collect();
        let settings = settings().with_filtered_words(words);
        let ask = |page: usize| {
            let command = steve_types(&format!("!be PolarBlunk catacombs {page}"));
            asked_with(settings.clone(), command, &profile, all_families)
        };
        let mut found: Vec<(u64, u64)> = Vec::new();
        let mut page = 1;
        while found.len() < counts.len() {
            let (line, post) = ask(page);
            assert!(matches(PRIDGE_AREA, &line), "{page}: {line}");
            // The room beside "gc " and the ending for a repeat of the longest line.
            assert!(line.len() <= 252 - 40, "{page}: {line}");
            assert!(!line.contains('…'), "{page}: {line}");
            let (_, entries) = line.split_once("(kdr):").unwrap();
            let before = found.len();
            found.extend(
                (pattern.captures_iter(entries))
                    .map(|groups| (groups[1].parse().unwrap(), groups[2].parse().unwrap())),
            );
            assert!(found.len() > before, "{page}: {line}");
            // The bridge channel shows a line with a filtered word as it is.
            if filtered.is_empty() {
                let left = counts.len() - found.len();
                let next = format!(
                    "\n-# !be PolarBlunk catacombs {} shows more, {left} families left",
                    page + 1
                );
                assert_eq!(post.ends_with(&next), left > 0, "{page}: {post}");
                assert_eq!(post.contains("-#"), left > 0, "{page}: {post}");
            }
            page += 1;
        }
        assert_eq!(found, counts, "{filtered:?}");
        let last = page - 1;
        assert!(last > 2, "{last}");
        let nothing = format!("PolarBlunk (Apple) has only {last} pages for Catacombs.");
        assert_eq!(ask(page), (nothing.clone(), nothing));
    }
}

#[test]
fn a_page_after_the_last_one_says_how_many_there_are() {
    let two = "PolarBlunk (Apple) has only 2 pages for Crimson Isle.";
    let one = "PolarBlunk (Apple) has only 1 page for Lotus Atoll.";
    let none = "PolarBlunk (Apple) has no Fishing kills or deaths.";
    let croaker = profile(&[("atoll_croaker_45", 1)], &[]);
    for (typed, profiles, expected) in [
        ("crimson isle 3", crimson_isle(), two),
        ("crimson isle 99999999999999999999999", crimson_isle(), two),
        ("lotus atoll 2", croaker.clone(), one),
        ("fishing 2", croaker, none),
    ] {
        for command in from_both(&format!("!be PolarBlunk {typed}")) {
            let answer = shown(command, &profiles);
            assert_eq!(answer, (expected.into(), expected.into()), "{typed}");
        }
    }
}

#[test]
fn only_a_whole_number_from_1_on_at_the_end_is_a_page() {
    for typed in [
        "crimson isle 0",
        "crimson isle x7f",
        "crimson isle 2 x7f",
        "crimson isle ii",
        "crimson isle 1.5",
        "crimson isle -2",
        "crimson 2 isle",
        "2",
        "xyzzy 2",
    ] {
        let command = steve_types(&format!("!be PolarBlunk {typed}"));
        assert_eq!(shown(command, &crimson_isle()).0, UNKNOWN, "{typed}");
    }
}

#[test]
fn a_family_has_one_page_and_ignores_the_number_after_its_name() {
    let of = |typed: &str| {
        let command = steve_types(&format!("!be PolarBlunk {typed}"));
        shown(command, &crimson_isle())
    };
    let duke = of("barbarian duke x");
    assert!(duke.0.starts_with("Barbarian Duke X data "), "{duke:?}");
    for typed in [
        "barbarian duke x 1",
        "barbarian duke 2",
        "duke 10",
        "duke 99",
    ] {
        assert_eq!(of(typed), duke, "{typed}");
    }
}

// Each name also finds itself with a page after it, so the command for the next page works.
#[test]
fn no_name_of_a_family_or_an_area_is_read_as_a_name_and_a_page() {
    let names: std::collections::BTreeSet<String> = names().into_iter().flatten().collect();
    assert_eq!(names.len(), 387);
    let empty = profile(&[], &[]);
    for name in names {
        let (mut core, mut now) = settled_core_with(knows_steve());
        for page in ["", " 1", " 2", " 5", " 10", " 20"] {
            let command = steve_types(&format!("!be PolarBlunk {}{page}", name.to_lowercase()));
            let (actions, _) = answered(&mut core, command, now, &empty, all_families);
            let (line, _) = told(shown_over_time(&mut core, actions, now));
            let expected = format!("gc PolarBlunk (Apple) has no {name} kills or deaths.");
            assert_eq!(line, expected, "{name}{page}");
            now += Duration::from_secs(10);
        }
    }
}
