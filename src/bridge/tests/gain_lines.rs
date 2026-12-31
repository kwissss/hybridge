// The line of each command that shows a gain, in the game and in a bridge channel.
use serde_json::{Value, json};

use super::gains::{DAY, World, found, profile};
use super::next_rank_promotions::failed;
use super::*;

fn mined(crystals: &[u64]) -> Value {
    let kinds = ["jade", "amber", "amethyst", "sapphire", "topaz"];
    let crystals = (kinds.iter().zip(crystals))
        .map(|(kind, count)| (format!("{kind}_crystal"), json!({"total_placed": count})))
        .collect();
    json!({"mining_core": {"crystals": Value::Object(crystals)}})
}

fn corpses(looted: Value, mineshafts: u64) -> Value {
    json!({"glacite_player_data": {"corpses_looted": looted, "mineshafts_entered": mineshafts}})
}

fn trees(gifts: Value) -> Value {
    json!({"foraging": {"tree_gifts": gifts}})
}

fn ores(total: u64, today: u64) -> Value {
    json!({
        "player_stats": {"pets": {"milestone": {"ores_mined": total}}},
        // The day of wall(0).
        "mining_core": {
            "daily_ores_mined_day": 19_675, "daily_ores_mined": today,
            "daily_ores_mined_day_gemstone": 19_675, "daily_ores_mined_gemstone": today,
        },
    })
}

fn ritual(burrows: u64, chains: u64, kills: Value) -> Value {
    json!({"player_stats": {
        "mythos": {
            "burrows_dug_next": {"total": burrows}, "burrows_chains_complete": {"total": chains},
        },
        "kills": kills,
    }})
}

fn fished(catches: u64, others: u64) -> Value {
    json!({"player_stats": {
        "items_fished": {
            "total": catches, "treasure": others, "large_treasure": others,
            "outstanding": others, "trophy_frog": others,
        },
        "pets": {"milestone": {"sea_creatures_killed": others}},
    }})
}

fn kuudra(tiers: Value) -> Value {
    json!({"nether_island_player_data": {"kuudra_completed_tiers": tiers}})
}

fn gifts(given: u64, received: u64) -> Value {
    json!({"player_stats": {"gifts": {"total_given": given, "total_received": received}}})
}

fn safari(biomes: Value, sparkling: u64) -> Value {
    json!({"safari": {
        "biome_captures": biomes,
        "discovered_critters": ["a", "b"],
        "total_captured_sparkling_critters": sparkling,
    }})
}

fn worms(kills: Value) -> Value {
    json!({"player_stats": {"kills": kills}})
}

// Each command with the member of a day ago, the one of now, and the text in a bridge channel. The
// line in the game is the same without the bold.
fn commands() -> [(&'static str, Value, Value, &'static str); 10] {
    [
        (
            "!scatha",
            worms(json!({"worm_5": 379, "scatha_10": 100})),
            worms(json!({"worm_5": 380, "scatha_10": 101})),
            "**PolarBlunk** (Apple) killed **380** (+1) Stoneworms and **101** (+1) Scathas (21%).",
        ),
        (
            "!trees",
            trees(json!({"FIG": 700, "HELIX": 500, "milestone_tier_claimed": 3})),
            trees(json!({"FIG": 1_904, "MANGROVE": 1, "HELIX": 500})),
            "**PolarBlunk** (Apple) **2,405** (+1,205) Tree Gifts, Fig 1,904 (+1,204), Helix 500, Mangrove 1 (+1)",
        ),
        (
            "!nucleus",
            mined(&[50, 51, 52, 53]),
            mined(&[60, 61, 62, 63, 58]),
            "**PolarBlunk** (Apple) **58** (+58) Crystal Nucleus runs, **950** Mines of Divan treasures on all profiles",
        ),
        (
            "!corpses",
            corpses(json!({"lapis": 10, "umber": 5}), 7),
            corpses(json!({"lapis": 12, "umber": 5, "vanguard": 1}), 9),
            "**PolarBlunk** (Apple) **18** (+3) corpses, Lapis 12 (+2), Umber 5, Tungsten 0, Vanguard 1 (+1), from 9 (+2) mineshafts",
        ),
        (
            "!ores",
            ores(1_000_000, 10),
            ores(1_204_300, 900),
            "**PolarBlunk** (Apple) **1,204,300** (+204,300) ores mined, 900 today (Gemstone 900)",
        ),
        (
            "!diana",
            ritual(100, 20, json!({"minos_inquisitor_750": 3, "sphinx": 2})),
            ritual(
                150,
                25,
                json!({"minos_inquisitor_750": 4, "sphinx": 2, "manticore": 1}),
            ),
            "**PolarBlunk** (Apple) dug **150** (+50) burrows, finished **25** (+5) chains, and killed **4** (+1) Inquisitors, **1** (+1) Manticore, and **2** Sphinxes.",
        ),
        (
            "!fishing",
            fished(100, 1),
            fished(150, 2),
            "**PolarBlunk** (Apple) **150** (+50) catches, **2** sea creatures, **2** good catches, **2** great catches, **2** outstanding catches, **2** trophy frogs",
        ),
        (
            "!kuudra",
            kuudra(json!({"none": 5, "infernal": 6})),
            kuudra(json!({"none": 5, "hot": 1, "infernal": 9})),
            "**PolarBlunk** (Apple) **15** (+4) Kuudra runs, Basic 5, Hot 1 (+1), Burning 0, Fiery 0, Infernal 9 (+3)",
        ),
        (
            "!gifts",
            gifts(5, 9),
            gifts(6, 12),
            "**PolarBlunk** (Apple) has given **6** (+1) gifts and received **12** (+3).",
        ),
        (
            "!safari",
            safari(json!({"icy": 5, "forest": 3}), 1),
            safari(json!({"icy": 5, "forest": 9, "haunted": 1}), 3),
            "**PolarBlunk** (Apple) **15** (+7) critters, Critterdex 2 of 37, Forest 9 (+6), Icy 5, Haunted 1 (+1), Cavern 0, **3** (+2) sparkling",
        ),
    ]
}

// Hypixel's answers with this member, and with 950 treasures.
fn answers(member: &Value) -> impl Fn(Fetch) -> Event {
    let profiles = found(&[profile(member)]);
    move |fetch| match fetch {
        Fetch::Player(_) => fetched(fetch, &super::nucleus::found(950)),
        _ => profiles(fetch),
    }
}

#[test]
fn each_command_shows_its_gains_in_the_game_and_in_a_bridge_channel() {
    for (command, before, now, expected) in commands() {
        let mut world = World::new();
        world.read_before(DAY, &[profile(&before)]);
        let shown = world.asks(0, &format!("{command} PolarBlunk"), &answers(&now));
        assert_eq!(shown.post, expected);
        assert_eq!(shown.line, expected.replace("**", ""));
    }
}

// The longest name of a player and of a profile, with each number at 1,234,567 or above. Six lines
// have room for their gains also then.
#[test]
fn a_line_that_is_too_long_loses_all_its_gains_in_the_game_and_keeps_them_on_discord() {
    const MANY: u64 = 1_234_567;
    let biomes =
        |count: u64| json!({"cavern": count, "forest": count, "icy": count, "haunted": count});
    let looted =
        |count: u64| json!({"lapis": count, "umber": count, "tungsten": count, "vanguard": count});
    let tiers = |count: u64| json!({"none": count, "hot": count, "burning": count, "fiery": count, "infernal": count});
    let elusive = |count: u64| {
        json!({
            "minos_inquisitor": count, "king_minos": count, "manticore": count, "sphinx": count,
        })
    };
    let given = |count: u64| json!({"FIG": count, "MANGROVE": count, "HELIX": count});
    type Member<'a> = &'a dyn Fn(u64) -> Value;
    let rows: [(&str, Member, bool, &str); 10] = [
        (
            "!scatha",
            &|count| worms(json!({"worm": count, "scatha": count})),
            true,
            "{player} (Pomegranate) killed 1,234,567 (+1,234,567) Stoneworms and 1,234,567 (+1,234,567) Scathas (50%).",
        ),
        (
            "!trees",
            &|count| trees(given(count)),
            true,
            "{player} (Pomegranate) 3,703,701 (+3,703,701) Tree Gifts, Fig 1,234,567 (+1,234,567), Mangrove 1,234,567 (+1,234,567), Helix 1,234,567 (+1,234,567)",
        ),
        (
            "!nucleus",
            &|count| mined(&[count; 5]),
            true,
            "{player} (Pomegranate) 1,234,567 (+1,234,567) Crystal Nucleus runs, 950 Mines of Divan treasures on all profiles",
        ),
        (
            "!corpses",
            &|count| corpses(looted(count), count),
            false,
            "{player} (Pomegranate) 4,938,268 (+4,938,268) corpses, Lapis 1,234,567 (+1,234,567), Umber 1,234,567 (+1,234,567), Tungsten 1,234,567 (+1,234,567), Vanguard 1,234,567 (+1,234,567), from 1,234,567 (+1,234,567) mineshafts",
        ),
        (
            "!ores",
            &|count| ores(count, count),
            true,
            "{player} (Pomegranate) 1,234,567 (+1,234,567) ores mined, 1,234,567 today (Gemstone 1,234,567)",
        ),
        (
            "!diana",
            &|count| ritual(count, count, elusive(count)),
            false,
            "{player} (Pomegranate) dug 1,234,567 (+1,234,567) burrows, finished 1,234,567 (+1,234,567) chains, and killed 1,234,567 (+1,234,567) Inquisitors, 1,234,567 (+1,234,567) King Minos, 1,234,567 (+1,234,567) Manticores, and 1,234,567 (+1,234,567) Sphinxes.",
        ),
        (
            "!fishing",
            &|count| fished(count, MANY),
            true,
            "{player} (Pomegranate) 1,234,567 (+1,234,567) catches, 1,234,567 sea creatures, 1,234,567 good catches, 1,234,567 great catches, 1,234,567 outstanding catches, 1,234,567 trophy frogs",
        ),
        (
            "!kuudra",
            &|count| kuudra(tiers(count)),
            false,
            "{player} (Pomegranate) 6,172,835 (+6,172,835) Kuudra runs, Basic 1,234,567 (+1,234,567), Hot 1,234,567 (+1,234,567), Burning 1,234,567 (+1,234,567), Fiery 1,234,567 (+1,234,567), Infernal 1,234,567 (+1,234,567)",
        ),
        (
            "!gifts",
            &|count| gifts(count, count),
            true,
            "{player} (Pomegranate) has given 1,234,567 (+1,234,567) gifts and received 1,234,567 (+1,234,567).",
        ),
        (
            "!safari",
            &|count| safari(biomes(count), count),
            false,
            "{player} (Pomegranate) 4,938,268 (+4,938,268) critters, Critterdex 2 of 37, Cavern 1,234,567 (+1,234,567), Forest 1,234,567 (+1,234,567), Icy 1,234,567 (+1,234,567), Haunted 1,234,567 (+1,234,567), 1,234,567 (+1,234,567) sparkling",
        ),
    ];
    let gain = regex::Regex::new(r" \(\+[\d,]+\)").unwrap();
    for (command, member, fits, line) in rows {
        // The underscore is a character that Discord text escapes.
        let player = "ExampleMember_01";
        let pomegranate = |count| {
            let mut profile = profile(&member(count));
            profile["cute_name"] = "Pomegranate".into();
            profile
        };
        let world = || {
            let mut world = World::with(settings(), player);
            world.read_before(DAY, &[pomegranate(0)]);
            world
        };
        let now = pomegranate(MANY);
        let answers = |fetch| match fetch {
            Fetch::Player(_) => fetched(fetch, &super::nucleus::found(950)),
            _ => found(std::slice::from_ref(&now))(fetch),
        };
        let question = format!("{command} {player}");
        let shown = world().asks(0, &question, &answers);
        let whole = line.replace("{player}", player);
        let without = gain.replace_all(&whole, "").into_owned();
        let in_game = if fits { &whole } else { &without };
        assert_eq!(shown.line, *in_game, "{command}");
        let tries = world().tries(&question, &answers);
        assert_eq!(tries.len(), 2, "{tries:?}");
        assert!(tries[1].starts_with(&format!("gc {in_game} ")), "{tries:?}");
        assert_eq!(
            shown.post.replace("**", "").replace('\\', ""),
            whole,
            "{command}"
        );
    }
}

// The age of old data takes the room of the gains.
#[test]
fn a_line_that_only_the_age_makes_too_long_loses_its_gains_too() {
    const HOUR: u64 = 3_600;
    let member = |count: u64, mineshafts: u64| {
        let mut profile = profile(&corpses(
            json!({"lapis": count, "umber": count, "tungsten": count, "vanguard": count}),
            mineshafts,
        ));
        profile["cute_name"] = "Pomegranate".into();
        profile
    };
    let player = "ExampleMember_01";
    let mut world = World::with(settings(), player);
    world.read_before(DAY, &[member(0, 0)]);
    let question = format!("!corpses {player}");
    let whole = "ExampleMember_01 (Pomegranate) 493,824 (+493,824) corpses, Lapis 123,456 (+123,456), Umber 123,456 (+123,456), Tungsten 123,456 (+123,456), Vanguard 123,456 (+123,456), from 1,234,567 (+1,234,567) mineshafts";
    let fresh = world.asks(0, &question, &found(&[member(123_456, 1_234_567)]));
    assert_eq!(fresh.line, whole);
    let old = world.asks(5 * HOUR, &question, &|fetch| failed(&fetch));
    assert_eq!(
        old.line,
        "ExampleMember_01 (Pomegranate) 493,824 corpses, Lapis 123,456, Umber 123,456, Tungsten 123,456, Vanguard 123,456, from 1,234,567 mineshafts (5h old)"
    );
    let post = old.post.replace("**", "").replace('\\', "");
    assert_eq!(post, format!("{whole}\n-# Updated <t:1700000003:R>."));
}
