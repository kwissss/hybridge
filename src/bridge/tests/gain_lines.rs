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

fn secrets(count: u64) -> Value {
    json!({"dungeons": {"secrets": count}})
}

fn milestone(claimed: u64) -> Value {
    json!({"bestiary": {"milestone": {"last_claimed_milestone": claimed}}})
}

fn dragons(eyes: u64, summoned: u64, damage: u64) -> Value {
    json!({"player_stats": {"end_island": {"dragon_fight": {
        "summoning_eyes_contributed": {"total": eyes},
        "amount_summoned": {"total": summoned},
        "most_damage": {"best": damage},
    }}}})
}

fn fused(fusions: u64) -> Value {
    json!({
        "shards": {"owned": [{"type": "A"}, {"type": "B"}], "fused": fusions},
        "attributes": {"stacks": {"a": 1}},
    })
}

fn chocolate(all_time: u64) -> Value {
    json!({"events": {"easter": {
        "chocolate_level": 6, "total_chocolate": all_time, "rabbits": {"aaron": 1},
    }}})
}

fn motes(earned: u64) -> Value {
    json!({
        "rift": {"enigma": {"found_souls": ["a"]}},
        "player_stats": {"rift": {"lifetime_motes_earned": earned}},
    })
}

fn crafted(minions: usize) -> Value {
    let ids: Vec<String> = (1..=minions).map(|tier| format!("WHEAT_{tier}")).collect();
    json!({"player_data": {"crafted_generators": ids}})
}

fn mobs(total: u64) -> Value {
    json!({"player_stats": {
        "kills": {"total": total, "zombie_5": 7}, "deaths": {"total": total, "void": 3},
    }})
}

// Each command with the member of a day ago, the one of now, and the text in a bridge channel. The
// line in the game is the same without the bold.
pub(super) fn commands() -> [(&'static str, Value, Value, &'static str); 20] {
    [
        (
            "!scatha",
            worms(json!({"worm_5": 411, "scatha_10": 97})),
            worms(json!({"worm_5": 412, "scatha_10": 98})),
            "**PolarBlunk** (Apple) killed **412** (+1) Stoneworms and **98** (+1) Scathas (19%).",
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
            "!fairysouls",
            json!({"fairy_soul": {"total_collected": 236}}),
            json!({"fairy_soul": {"total_collected": 240}}),
            "**PolarBlunk** (Apple) has found **240** (+4) Fairy Souls.",
        ),
        (
            "!safari",
            safari(json!({"icy": 5, "forest": 3}), 1),
            safari(json!({"icy": 5, "forest": 9, "haunted": 1}), 3),
            "**PolarBlunk** (Apple) **15** (+7) critters, Critterdex 2 of 37, Forest 9 (+6), Icy 5, Haunted 1 (+1), Cavern 0, **3** (+2) sparkling",
        ),
        (
            "!catacombs",
            secrets(1_200),
            secrets(1_234),
            "**PolarBlunk** (Apple) Catacombs **0.0**, 1,234 (+34) secrets, class average 0.0, Healer 0, Mage 0, Berserk 0, Archer 0, Tank 0",
        ),
        (
            "!bestiary",
            milestone(369),
            milestone(371),
            "**PolarBlunk** (Apple) bestiary milestone **371** (+2), counting claimed rewards",
        ),
        (
            "!dragons",
            dragons(100, 30, 1_000),
            dragons(108, 31, 2_000),
            "**PolarBlunk** (Apple) placed **108** (+8) Summoning Eyes for **31** (+1) dragons, most damage to one **2K**.",
        ),
        (
            "!shards",
            fused(10),
            fused(1_300),
            "**PolarBlunk** (Apple) owns **2** different shards, has **1** attribute, and did **1,300** (+1,290) fusions.",
        ),
        // A shortened gain is shortened on its own.
        (
            "!chocolate",
            chocolate(1_199_650),
            chocolate(1_200_000),
            "**PolarBlunk** (Apple) Chocolate Factory prestige **6**, **1.2M** (+350) all-time chocolate, **1** unique rabbit",
        ),
        (
            "!minions",
            crafted(4),
            crafted(6),
            "**PolarBlunk** (Apple) **6** (+2) unique minions, **6** minion slots, next slot at 15",
        ),
        (
            "!kills",
            mobs(1_000),
            mobs(2_204),
            "**PolarBlunk** (Apple) killed **2,204** (+1,204) mobs, top kills Zombie 7.",
        ),
        (
            "!deaths",
            mobs(1_000),
            mobs(1_001),
            "**PolarBlunk** (Apple) died **1,001** (+1) times, Void 3",
        ),
        (
            "!rift",
            motes(1_000_000),
            motes(3_450_000),
            "**PolarBlunk** (Apple) has **0** of 8 Timecharms, **1** of 52 Enigma Souls, and earned **3.5M** (+2.5M) Motes in all.",
        ),
    ]
}

// Hypixel's answers with this profile, and with 950 treasures.
pub(super) fn answers_with(profile: &Value) -> impl Fn(Fetch) -> Event + use<> {
    let profiles = found(std::slice::from_ref(profile));
    move |fetch| match fetch {
        Fetch::Player(_) => fetched(fetch, &super::nucleus::found(950)),
        Fetch::BestiaryFamilies => super::bestiary::families(),
        Fetch::Collections => super::collections::collections(),
        _ => profiles(fetch),
    }
}

#[test]
fn each_command_shows_its_gains_in_the_game_and_in_a_bridge_channel() {
    for (command, before, now, expected) in commands() {
        let mut world = World::new();
        world.read_before(DAY, &[profile(&before)]);
        let shown = world.asks(
            0,
            &format!("{command} PolarBlunk"),
            &answers_with(&profile(&now)),
        );
        assert_eq!(shown.post, expected);
        assert_eq!(shown.line, expected.replace("**", ""));
    }
}

// The longest name of a player and of a profile, with each number at 1,234,567 or above. Most lines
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
    let rows: [(&str, Member, bool, &str); 18] = [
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
            "!fairysouls",
            &|count| json!({"fairy_soul": {"total_collected": count}}),
            true,
            "{player} (Pomegranate) has found 1,234,567 (+1,234,567) Fairy Souls.",
        ),
        (
            "!safari",
            &|count| safari(biomes(count), count),
            false,
            "{player} (Pomegranate) 4,938,268 (+4,938,268) critters, Critterdex 2 of 37, Cavern 1,234,567 (+1,234,567), Forest 1,234,567 (+1,234,567), Icy 1,234,567 (+1,234,567), Haunted 1,234,567 (+1,234,567), 1,234,567 (+1,234,567) sparkling",
        ),
        (
            "!catacombs",
            &|count| secrets(count),
            true,
            "{player} (Pomegranate) Catacombs 0.0, 1,234,567 (+1,234,567) secrets, class average 0.0, Healer 0, Mage 0, Berserk 0, Archer 0, Tank 0",
        ),
        (
            "!bestiary",
            &|count| milestone(count),
            true,
            "{player} (Pomegranate) bestiary milestone 1,234,567 (+1,234,567), counting claimed rewards",
        ),
        (
            "!dragons",
            &|count| dragons(count, count, MANY),
            true,
            "{player} (Pomegranate) placed 1,234,567 (+1,234,567) Summoning Eyes for 1,234,567 (+1,234,567) dragons, most damage to one 1.2M.",
        ),
        (
            "!shards",
            &|count| fused(count),
            true,
            "{player} (Pomegranate) owns 2 different shards, has 1 attribute, and did 1,234,567 (+1,234,567) fusions.",
        ),
        (
            "!chocolate",
            &|count| chocolate(count),
            true,
            "{player} (Pomegranate) Chocolate Factory prestige 6, 1.2M (+1.2M) all-time chocolate, 1 unique rabbit",
        ),
        (
            "!minions",
            &|count| crafted(if count > 0 { 1_234 } else { 0 }),
            true,
            "{player} (Pomegranate) 1,234 (+1,234) unique minions, 27 minion slots",
        ),
        (
            "!rift",
            &|count| motes(count),
            true,
            "{player} (Pomegranate) has 0 of 8 Timecharms, 1 of 52 Enigma Souls, and earned 1.2M (+1.2M) Motes in all.",
        ),
    ];
    for (command, member, fits, line) in rows {
        let (before, now) = (member(0), member(MANY));
        shows_at_most(&format!("{command} {{player}}"), &before, &now, fits, line);
    }
}

// The answer to a player and on a profile with the longest names. The line has all its gains, which
// only the bridge channel shows when the game has no room for them.
pub(super) fn shows_at_most(command: &str, before: &Value, now: &Value, fits: bool, line: &str) {
    let gain = regex::Regex::new(r" \([+-][\d,.KMB]+\)").unwrap();
    // The underscore is a character that Discord text escapes.
    let player = "ExampleMember_01";
    let pomegranate = |member: &Value| {
        let mut profile = profile(member);
        profile["cute_name"] = "Pomegranate".into();
        profile
    };
    let world = || {
        let mut world = World::with(settings(), player);
        world.read_before(DAY, &[pomegranate(before)]);
        world
    };
    let answers = answers_with(&pomegranate(now));
    let question = command.replace("{player}", player);
    let shown = world().asks(0, &question, &answers);
    let whole = line.replace("{player}", player);
    let without = gain.replace_all(&whole, "").into_owned();
    let in_game = if fits { &whole } else { &without };
    assert_eq!(shown.line, *in_game, "{command}");
    let tries = world().tries(&question, &answers);
    assert_eq!(tries.len(), 2, "{tries:?}");
    assert!(tries[1].starts_with(&format!("gc {in_game} ")), "{tries:?}");
    let post = shown.post.replace("**", "").replace('\\', "");
    // Two commands add a line in small text.
    assert_eq!(post.lines().next(), Some(whole.as_str()), "{command}");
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
