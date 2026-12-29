// The kills and the deaths of each family in one area of the bestiary.
use super::bestiary::{profile, shown};
use super::fun::steve_types;
use super::lookups::prefix_from;
use super::skyblock_lookups::matches;

// The pattern from formats_default.json, and the one that SpecialFunctions.kt reads the families
// with, of shrimple-guild/pridge at commit 480d447. In Java, `\w` is only ASCII.
const PRIDGE_AREA: &str = r"^(.+) bestiary for (.+) \((.+)\) k\/d \(kdr\): (.+)$";
const PRIDGE_FAMILY: &str = r"((?-u:\w)[(?-u:\w)\s]*?) (\d+)/(\d+)(?: \(([\d.]+)\))?";

fn asked(area: &str, kills: &[(&str, u64)], deaths: &[(&str, u64)]) -> (String, String) {
    let command = format!("!be PolarBlunk {area}");
    let profiles = profile(kills, deaths);
    let in_game = shown(steve_types(&command), &profiles);
    assert_eq!(shown(prefix_from(7, &command), &profiles), in_game);
    in_game
}

// The name, the kills, the deaths, and the KDR of each family that Pridge finds in the line.
fn read_by_pridge(line: &str) -> Vec<[String; 4]> {
    assert!(matches(PRIDGE_AREA, line), "{line}");
    let (_, families) = line.split_once("(kdr): ").unwrap();
    let pattern = regex::Regex::new(PRIDGE_FAMILY).unwrap();
    (pattern.captures_iter(families))
        .map(|groups| {
            [1, 2, 3, 4].map(|at| {
                groups
                    .get(at)
                    .map_or("", |group| group.as_str())
                    .to_string()
            })
        })
        .collect()
}

#[test]
fn an_area_shows_its_families_with_the_most_kills_first() {
    let kills = [("atoll_croaker_45", 85), ("drowned_captain_74", 120)];
    let deaths = [("drowned_captain_74", 2), ("frog_prince_132", 3)];
    let (line, post) = asked("lotus atoll", &kills, &deaths);
    assert_eq!(
        line,
        "Lotus Atoll bestiary for PolarBlunk (Apple) k/d (kdr): Drowned Captain 120/2 (60.00) \
         Atoll Croaker 85/0 Frog Prince 0/3 (0.00)"
    );
    assert_eq!(
        read_by_pridge(&line),
        [
            ["Drowned Captain", "120", "2", "60.00"],
            ["Atoll Croaker", "85", "0", ""],
            ["Frog Prince", "0", "3", "0.00"],
        ]
    );
    assert_eq!(
        post,
        "Lotus Atoll bestiary for **PolarBlunk** (Apple) k/d (kdr):\n\
         Drowned Captain **120/2** (60.00)\n\
         Atoll Croaker **85/0**\n\
         Frog Prince **0/3** (0.00)\n\
         -# Read from Hypixel <t:1700000003:R>."
    );
}

#[test]
fn a_family_without_a_kill_or_a_death_stays_out_of_its_area() {
    let (line, post) = asked("lotus atoll", &[("atoll_croaker_45", 1)], &[]);
    assert_eq!(
        line,
        "Lotus Atoll bestiary for PolarBlunk (Apple) k/d (kdr): Atoll Croaker 1/0"
    );
    assert!(!post.contains("Drowned"), "{post}");
    let (line, post) = asked("lotus atoll", &[("wiki_tiki_400", 5)], &[]);
    let nothing = "PolarBlunk (Apple) has no Lotus Atoll kills or deaths.";
    let with_age = format!("{nothing}\n-# Read from Hypixel <t:1700000003:R>.");
    assert_eq!([line.as_str(), post.as_str()], [nothing, &with_age]);
}

// The line leaves room for the ending that it gets when Hypixel refuses it as a repeat. Blaze 20/0
// would fit after Kada Knight, but Smoldering Blaze comes before it.
#[test]
fn a_full_line_ends_before_the_first_family_that_does_not_fit() {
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
    let (line, post) = asked("crimson isle", &kills, &deaths);
    assert_eq!(
        line,
        "Crimson Isle bestiary for PolarBlunk (Apple) k/d (kdr): Millennia Aged Blaze 9000/3 \
         (3000.00) Flaming Spider 8000/1 (8000.00) Magma Cube Rider 7000/0 Mushroom Bull 600/7 \
         (85.71) Kada Knight 500/0"
    );
    assert_eq!(
        read_by_pridge(&line),
        [
            ["Millennia Aged Blaze", "9000", "3", "3000.00"],
            ["Flaming Spider", "8000", "1", "8000.00"],
            ["Magma Cube Rider", "7000", "0", ""],
            ["Mushroom Bull", "600", "7", "85.71"],
            ["Kada Knight", "500", "0", ""],
        ]
    );
    assert_eq!(
        post,
        "Crimson Isle bestiary for **PolarBlunk** (Apple) k/d (kdr):\n\
         Millennia-Aged Blaze **9000/3** (3000.00)\n\
         Flaming Spider **8000/1** (8000.00)\n\
         Magma Cube Rider **7000/0**\n\
         Mushroom Bull **600/7** (85.71)\n\
         Kada Knight **500/0**\n\
         -# 4 more families didn't fit. Read from Hypixel <t:1700000003:R>."
    );

    let (_, post) = asked("crimson isle", &kills[..6], &deaths[..4]);
    let end = "\n-# 1 more family didn't fit. Read from Hypixel <t:1700000003:R>.";
    assert!(post.ends_with(end), "{post}");
}

#[test]
fn a_category_includes_the_families_of_its_subcategories() {
    let kills = [
        ("wiki_tiki_400", 9),
        ("sea_guardian_10", 8),
        ("alligator_120", 7),
        ("titanoboa_240", 6),
    ];
    let (line, post) = asked("fishing", &kills, &[("sea_guardian_10", 4)]);
    // One of its subcategories has its name too, and its families count once.
    assert_eq!(
        line,
        "Fishing bestiary for PolarBlunk (Apple) k/d (kdr): Wiki Tiki 9/0 Jumpin Jack 8/4 (2.00) \
         Alligator 7/0 Titanoboa 6/0"
    );
    assert_eq!(read_by_pridge(&line)[1], ["Jumpin Jack", "8", "4", "2.00"]);
    assert!(post.contains("\nJumpin' Jack **8/4** (2.00)\n"), "{post}");
    let (line, _) = asked("backwater bayou", &kills, &[]);
    assert_eq!(
        line,
        "Backwater Bayou bestiary for PolarBlunk (Apple) k/d (kdr): Alligator 7/0 Titanoboa 6/0"
    );
}

#[test]
fn two_areas_with_one_name_count_as_one() {
    let kills = [("sea_guardian_10", 8), ("batty_witch_60", 9)];
    let (line, _) = asked("spooky festival", &kills, &[]);
    assert_eq!(
        line,
        "Spooky Festival bestiary for PolarBlunk (Apple) k/d (kdr): Crazy Witch 9/0 Jumpin Jack 8/0"
    );
}

#[test]
fn at_each_step_of_the_search_a_family_comes_before_an_area() {
    let kills = [("enderman_45", 8), ("arachne_brood_100", 2)];
    for (typed, start) in [
        ("end", "Enderman (The End) data for "),
        ("the end", "The End bestiary for "),
        ("th en", "The End bestiary for "),
        ("spiders den", "Spider's Den bestiary for "),
        ("arach", "Arachne's Brood data for "),
        ("spidres den", "Spider's Den bestiary for "),
    ] {
        let (line, _) = asked(typed, &kills, &[]);
        assert!(line.starts_with(start), "{typed}: {line}");
    }
    // The place tells two families apart only where both could show.
    let (line, _) = asked("the end", &kills, &[]);
    assert_eq!(
        line,
        "The End bestiary for PolarBlunk (Apple) k/d (kdr): Enderman 8/0"
    );
}
