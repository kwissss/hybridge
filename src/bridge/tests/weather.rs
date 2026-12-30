// `!weather`: the mild and the extreme weather of SkyBlock. The times and the weathers of the islands
// are those of https://hypixelskyblock.minecraft.wiki/w/Weather on 2026-12-29.
use super::fun::steve_types;
use super::live_answers::{from_both, told};
use super::lookups::prefix_from;
use super::next_mayor::core_at;
use super::repeat_endings::tries_of;
use super::*;

// 2026-12-27T00:00:00Z.
const MIDNIGHT: u64 = 1_798_329_600;

const fn utc(hour: u64, minute: u64, second: u64) -> u64 {
    MIDNIGHT + hour * 3600 + minute * 60 + second
}

// The line in the game and the text in the bridge channel.
fn asked(time: u64, asks: Event) -> (String, String) {
    let (mut core, now) = core_at(settings(), time);
    let actions = core.handle(asks, now);
    let (line, post) = told(shown_over_time(&mut core, actions, now));
    (line.strip_prefix("gc ").expect(&line).into(), post)
}

fn line_at(time: u64, command: &str) -> String {
    asked(time, prefix_from(7, command)).0
}

// Extreme weather starts at 02:35 and 05:35, and mild weather at 03:35, 04:35, and 06:35.
#[test]
fn weather_shows_the_next_or_running_mild_and_extreme_weather() {
    for (time, expected) in [
        (utc(1, 13, 0), "Mild weather in 22m, extreme in 1h 22m"),
        // Around a mild weather.
        (utc(3, 34, 59), "Mild weather in 1s, extreme in 2h"),
        (
            utc(3, 35, 0),
            "Mild weather now (ends in 20m), extreme in 2h",
        ),
        (
            utc(3, 43, 0),
            "Mild weather now (ends in 12m), extreme in 1h 52m",
        ),
        (
            utc(3, 54, 59),
            "Mild weather now (ends in 1s), extreme in 1h 40m",
        ),
        (utc(3, 55, 0), "Mild weather in 40m, extreme in 1h 40m"),
        // Around an extreme weather.
        (utc(5, 34, 59), "Extreme weather in 1s, mild in 1h"),
        (
            utc(5, 35, 0),
            "Extreme weather now (ends in 20m), mild in 1h",
        ),
        (
            utc(5, 43, 0),
            "Extreme weather now (ends in 12m), mild in 52m",
        ),
        (
            utc(5, 54, 59),
            "Extreme weather now (ends in 1s), mild in 40m 1s",
        ),
        (utc(5, 55, 0), "Mild weather in 40m, extreme in 2h 40m"),
        // Over midnight.
        (
            utc(23, 54, 59),
            "Extreme weather now (ends in 1s), mild in 40m 1s",
        ),
        (utc(23, 55, 0), "Mild weather in 40m, extreme in 2h 40m"),
        (utc(23, 59, 59), "Mild weather in 35m 1s, extreme in 2h 35m"),
        (utc(24, 0, 0), "Mild weather in 35m, extreme in 2h 35m"),
    ] {
        assert_eq!(line_at(time, "!weather"), expected, "{time}");
    }
}

#[test]
fn each_extreme_weather_of_a_day_starts_at_the_time_of_the_wiki() {
    let extreme: Vec<u64> = (0..24)
        .filter(|hour| line_at(utc(*hour, 35, 0), "!weather").starts_with("Extreme weather now"))
        .collect();
    assert_eq!(extreme, [2, 5, 8, 11, 14, 17, 20, 23]);
}

// 1798342500 is 03:35 and 1798349700 is 05:35.
#[test]
fn weather_shows_live_times_on_a_line_each_in_the_bridge_channel() {
    for (time, expected) in [
        (
            utc(3, 13, 0),
            "**Mild weather** <t:1798342500:R>, <t:1798342500:t>\n\
             **Extreme weather** <t:1798349700:R>, <t:1798349700:t>",
        ),
        (
            utc(3, 43, 0),
            "**Mild weather** now (ends <t:1798343700:R>, <t:1798343700:t>)\n\
             **Extreme weather** <t:1798349700:R>, <t:1798349700:t>",
        ),
        (
            utc(5, 43, 0),
            "**Extreme weather** now (ends <t:1798350900:R>, <t:1798350900:t>)\n\
             **Mild weather** <t:1798353300:R>, <t:1798353300:t>",
        ),
    ] {
        for asks in from_both("!weather") {
            assert_eq!(asked(time, asks).1, expected);
        }
    }
}

// Each island with its mild and its extreme weather, by the wiki's table.
const ISLANDS: [(&str, &str, &str); 11] = [
    (
        "spider's den",
        "Spider's Den Rain (mild) {}, Fishing Speed +25, Combat Wisdom +5, Sea Creature Chance +2.5, Rain Slimes can spawn",
        "Spider's Den Thunderstorm (extreme) {}, Fishing Speed +50, Combat Wisdom +10, Sea Creature Chance +5, Rain Slimes and Toxic Rain Slimes can spawn",
    ),
    (
        "backwater bayou",
        "Backwater Bayou Smog (mild) {}, Fishing Speed +25, Treasure Chance +1, Sea Creature Chance +2.5",
        "Backwater Bayou Acid Rain (extreme) {}, Fishing Speed +50, Treasure Chance +2.5, Sea Creature Chance +5, +20% chance to catch 2 pieces of Junk at once",
    ),
    (
        "crimson isle",
        "Crimson Isle Ashfall (mild) {}, Fishing Speed +25, Trophy Chance +2.5, Combat Wisdom +5",
        "Crimson Isle Hellstorm (extreme) {}, Fishing Speed +50, Trophy Chance +5, Combat Wisdom +10, Trophy Fish are 5% more likely to be gold or diamond",
    ),
    (
        "moonglade marsh",
        "Moonglade Marsh Moonfall (mild) {}, Fishing Speed +25, Foraging Fortune +10, Sea Creature Chance +2.5",
        "Moonglade Marsh Thunderstorm (extreme) {}, Fishing Speed +50, Foraging Fortune +25, Sea Creature Chance +5, Forest Whispers +10%",
    ),
    (
        "lotus atoll",
        "Lotus Atoll Tropical Rain (mild) {}, Fishing Speed +25, Trophy Chance +2.5, Sea Creature Chance +2.5, Wetlands Frogs can be fished up",
        "Lotus Atoll Blossoming (extreme) {}, Fishing Speed +50, Trophy Chance +5, Sea Creature Chance +5, Trophy Frogs are 5% more likely to be gold or diamond",
    ),
    (
        "the garden",
        "The Garden Rain (mild) {}, Farming Fortune +25, Bonus Pest Chance +5, Overbloom +2.5",
        "The Garden Blooming (extreme) {}, Farming Fortune +50, Bonus Pest Chance +10, Overbloom +5, Sowdust +10%",
    ),
    (
        "dwarven mines",
        "Dwarven Mines Breeze (mild) {}, Mining Speed +100, Mining Fortune +25, Fishing Speed +25",
        "Dwarven Mines Mist (extreme) {}, Mining Speed +250, Mining Fortune +50, Fishing Speed +50, Mithril Powder +10%",
    ),
    (
        "crystal hollows",
        "Crystal Hollows Breeze (mild) {}, Mining Speed +100, Mining Fortune +25, Fishing Speed +25",
        "Crystal Hollows Rockfall (extreme) {}, Mining Speed +250, Mining Fortune +50, Fishing Speed +50, Gemstone Powder +10%",
    ),
    (
        "glacite tunnels",
        "Glacite Tunnels Breeze (mild) {}, Mining Speed +100, Mining Fortune +25, Fishing Speed +25",
        "Glacite Tunnels Snowstorm (extreme) {}, Mining Speed +250, Mining Fortune +50, Fishing Speed +50, Glacite Powder +10%",
    ),
    (
        "the end",
        "The End Wispfall (mild) {}, Mining Fortune +25, Combat Wisdom +5, Tracking +1",
        "The End Voidstorm (extreme) {}, Mining Fortune +50, Combat Wisdom +10, Tracking +2.5, Superior Dragon chance +1%",
    ),
    (
        "jerry's workshop",
        "Jerry's Workshop Breeze (mild) {}, Fishing Speed +25, Sea Creature Chance +5, Treasure Chance +2.5",
        "Jerry's Workshop Blizzard (extreme) {}, Fishing Speed +50, Sea Creature Chance +10, Treasure Chance +5, Ice Essence +10%",
    ),
];

// Hypixel refuses the first try as a repeat, and the second one has an ending, so both must fit.
#[test]
fn the_line_of_each_island_fits_in_the_game() {
    for (island, mild, extreme) in ISLANDS {
        for (time, line, when) in [
            // The longest times of a weather that runs and of the next one.
            (utc(3, 35, 1), mild, "now (ends in 19m 59s)"),
            (utc(5, 35, 1), extreme, "now (ends in 19m 59s)"),
            (utc(3, 13, 0), extreme, "in 2h 22m"),
        ] {
            let expected = format!("gc {}", line.replace("{}", when));
            let (mut core, now) = core_at(settings(), time);
            let tries = tries_of(&mut core, steve_types(&format!("!weather {island}")), now);
            let [first, second] = tries.as_slice() else {
                panic!("{island}: {tries:?}");
            };
            assert_eq!(*first, expected);
            assert!(second.starts_with(&format!("{expected} .")), "{second}");
        }
    }
}

#[test]
fn an_island_shows_both_weathers_with_live_times_in_the_bridge_channel() {
    let mild = ", Mining Speed +100, Mining Fortune +25, Fishing Speed +25";
    let extreme = ", Mining Speed +250, Mining Fortune +50, Fishing Speed +50, Mithril Powder +10%";
    for (time, line, expected) in [
        (
            utc(3, 13, 0),
            format!("Dwarven Mines Mist (extreme) in 2h 22m{extreme}"),
            format!(
                "**Dwarven Mines Breeze** (mild) <t:1798342500:R>, <t:1798342500:t>{mild}\n\
                 **Dwarven Mines Mist** (extreme) <t:1798349700:R>, <t:1798349700:t>{extreme}"
            ),
        ),
        (
            utc(3, 43, 0),
            format!("Dwarven Mines Breeze (mild) now (ends in 12m){mild}"),
            format!(
                "**Dwarven Mines Breeze** (mild) now (ends <t:1798343700:R>, <t:1798343700:t>){mild}\n\
                 **Dwarven Mines Mist** (extreme) <t:1798349700:R>, <t:1798349700:t>{extreme}"
            ),
        ),
        (
            utc(5, 43, 0),
            format!("Dwarven Mines Mist (extreme) now (ends in 12m){extreme}"),
            format!(
                "**Dwarven Mines Mist** (extreme) now (ends <t:1798350900:R>, <t:1798350900:t>){extreme}\n\
                 **Dwarven Mines Breeze** (mild) <t:1798353300:R>, <t:1798353300:t>{mild}"
            ),
        ),
    ] {
        for asks in from_both("!weather dwarven mines") {
            assert_eq!(asked(time, asks), (line.clone(), expected.clone()));
        }
    }
}

#[test]
fn an_island_needs_only_the_starts_of_the_words_of_its_name() {
    for (typed, island) in [
        ("dw", "Dwarven Mines"),
        ("DWARVEN", "Dwarven Mines"),
        ("cry hol", "Crystal Hollows"),
        ("spiders den", "Spider's Den"),
        ("jerry", "Jerry's Workshop"),
        ("garden", "The Garden"),
        ("end", "The End"),
        ("atoll ....", "Lotus Atoll"),
        ("moonglaed marsh", "Moonglade Marsh"),
    ] {
        let line = line_at(utc(3, 43, 0), &format!("!weather {typed}"));
        assert!(line.starts_with(&format!("{island} ")), "{typed}: {line}");
    }
}

#[test]
fn an_unknown_island_gets_an_example() {
    let answer = "No weather on that island, try dwarven mines.";
    for asks in from_both("!weather hub") {
        assert_eq!(asked(MIDNIGHT, asks), (answer.into(), answer.into()));
    }
}
