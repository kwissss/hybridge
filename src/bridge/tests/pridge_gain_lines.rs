// The answers with a gain that the Pridge mod draws as a block. It takes the first of its rules that
// matches a line.
use regex::Captures;
use serde_json::{Value, json};

use super::bestiary::{PRIDGE_BOTH, PRIDGE_NO_DEATHS, PRIDGE_NO_KILLS};
use super::collections::PRIDGE_NEXT_TIER;
use super::floors::PRIDGE_FLOOR;
use super::gain_lines::{answers_with, shows_at_most};
use super::gains::{DAY, Shown, World, profile};
use super::profile_lookups::PRIDGE_TROPHY_FISH;
use super::skyblock_lookups::{PRIDGE_LEVEL, PRIDGE_MAX_LEVEL, PRIDGE_SLAYER};

// In the order of formats_default.json.
const RULES: [&str; 9] = [
    PRIDGE_TROPHY_FISH,
    PRIDGE_SLAYER,
    PRIDGE_MAX_LEVEL,
    PRIDGE_LEVEL,
    PRIDGE_NO_DEATHS,
    PRIDGE_NO_KILLS,
    PRIDGE_NEXT_TIER,
    PRIDGE_BOTH,
    PRIDGE_FLOOR,
];

// The rule that draws the line, and the parts that it takes out of it.
fn drawn(line: &str) -> Option<(&'static str, Vec<String>)> {
    let texts = |found: Captures| {
        (found.iter().skip(1).flatten())
            .map(|part| part.as_str().to_string())
            .collect()
    };
    RULES.into_iter().find_map(|rule| {
        let found = regex::Regex::new(rule).unwrap().captures(line)?;
        Some((rule, texts(found)))
    })
}

fn level(xp: u64) -> Value {
    json!({"leveling": {"experience": xp}})
}

fn skill(id: &str, xp: u64) -> Value {
    json!({"player_data": {"experience": {id: xp, "SKILL_COMBAT": 1}}})
}

fn mage(xp: u64) -> Value {
    json!({"dungeons": {"player_classes": {"mage": {"experience": xp}}}})
}

fn zombies(xp: u64, kills: u64) -> Value {
    json!({"slayer": {"slayer_bosses": {"zombie": {"xp": xp, "boss_kills_tier_0": kills}}}})
}

fn floors(kind: &str, completions: Value) -> Value {
    json!({"dungeons": {"dungeon_types": {kind: {"tier_completions": completions}}}})
}

// Of the Wiki Tiki.
fn bestiary(kills: u64, deaths: u64) -> Value {
    json!({"bestiary": {
        "kills": {"wiki_tiki_400": kills}, "deaths": {"wiki_tiki_400": deaths},
    }})
}

fn trophy_fish(blobfish: u64, gushers: u64) -> Value {
    json!({"trophy_fish": {
        "rewards": [1], "blobfish_bronze": blobfish, "gusher_gold": gushers,
    }})
}

fn collected(item: &str, amount: u64) -> Value {
    json!({"collection": {item: amount}})
}

// The answer, with a record of a day ago when there is one. Discord text escapes the lines between
// the parts.
fn shown(command: &str, before: Option<&Value>, now: &Value) -> Shown {
    let mut world = World::new();
    if let Some(before) = before {
        world.read_before(DAY, &[profile(before)]);
    }
    let Shown { line, post } = world.asks(0, command, &answers_with(&profile(now)));
    let post = post.replace("\\|", "|");
    Shown { line, post }
}

#[test]
fn a_gain_in_the_game_shows_in_the_part_of_its_number_in_the_block_of_pridge() {
    type Row = (
        &'static str,
        Value,
        Value,
        &'static str,
        &'static str,
        &'static [(usize, &'static str)],
    );
    let rows: [Row; 13] = [
        (
            "!level PolarBlunk",
            level(53_900),
            level(53_923),
            "SkyBlock level for **PolarBlunk** (Apple): **539** | Total XP: 53,923 (+23) | XP for level 540: 77",
            PRIDGE_LEVEL,
            &[(4, "53,923 (+23)")],
        ),
        (
            "!skills PolarBlunk mining",
            skill("SKILL_MINING", 400),
            skill("SKILL_MINING", 500),
            "Mining level for **PolarBlunk** (Apple): **3** | Total XP: 500 (+100) | XP for level 4: 175",
            PRIDGE_LEVEL,
            &[(4, "500 (+100)")],
        ),
        // Hypixel leaves out a skill that the player never used.
        (
            "!skills PolarBlunk fishing",
            skill("SKILL_MINING", 1),
            skill("SKILL_FISHING", 55_172_500),
            "Fishing level for **PolarBlunk** (Apple): **50** | Total XP: 55,172,500 (+55,172,500) | Overflow XP: 75",
            PRIDGE_MAX_LEVEL,
            &[(4, "55,172,500 (+55,172,500)")],
        ),
        (
            "!catacombs PolarBlunk mage",
            mage(50),
            mage(60),
            "Mage level for **PolarBlunk** (Apple): **1** | Total XP: 60 (+10) | XP for level 2: 65",
            PRIDGE_LEVEL,
            &[(4, "60 (+10)")],
        ),
        (
            "!catacombs PolarBlunk mage",
            mage(569_809_640),
            mage(769_809_640),
            "Mage level for **PolarBlunk** (Apple): **51** | Total XP: 769,809,640 (+200,000,000) | Overflow XP: 200,000,000",
            PRIDGE_MAX_LEVEL,
            &[(4, "769,809,640 (+200,000,000)")],
        ),
        (
            "!slayer PolarBlunk zombie",
            zombies(500, 4),
            zombies(1_700, 5),
            "Zombie slayer data for **PolarBlunk** (Apple): Total XP: **1,700** (+1,200) | Tier kills: (5 | 0 | 0 | 0 | 0)",
            PRIDGE_SLAYER,
            &[(3, "1,700 (+1,200)")],
        ),
        // It leaves out a class and a slayer in the same way.
        (
            "!catacombs PolarBlunk mage",
            json!({"dungeons": {"player_classes": {"healer": {"experience": 5}}}}),
            mage(60),
            "Mage level for **PolarBlunk** (Apple): **1** | Total XP: 60 (+60) | XP for level 2: 65",
            PRIDGE_LEVEL,
            &[(4, "60 (+60)")],
        ),
        (
            "!slayer PolarBlunk zombie",
            json!({"slayer": {"slayer_bosses": {"spider": {"xp": 5}, "zombie": {}}}}),
            zombies(5, 1),
            "Zombie slayer data for **PolarBlunk** (Apple): Total XP: **5** (+5) | Tier kills: (1 | 0 | 0 | 0 | 0)",
            PRIDGE_SLAYER,
            &[(3, "5 (+5)")],
        ),
        (
            "!f7 PolarBlunk",
            floors("catacombs", json!({"7": 117})),
            floors("catacombs", json!({"7": 120})),
            "F7 data for **PolarBlunk** (Apple): Completions: **120** (+3) | Fastest time: none | Fastest time (S): none | Fastest time (S+): none",
            PRIDGE_FLOOR,
            &[(3, "120 (+3)")],
        ),
        (
            "!m2 PolarBlunk",
            floors("master_catacombs", json!({"1": 9})),
            floors("master_catacombs", json!({"1": 9, "2": 1})),
            "M2 data for **PolarBlunk** (Apple): Completions: **1** (+1) | Fastest time: none | Fastest time (S): none | Fastest time (S+): none",
            PRIDGE_FLOOR,
            &[(3, "1 (+1)")],
        ),
        // The highest floor of the last days was M1.
        (
            "!pb PolarBlunk",
            floors("master_catacombs", json!({"1": 9})),
            floors("master_catacombs", json!({"1": 9, "2": 2})),
            "M2 data for **PolarBlunk** (Apple): Completions: **2** (+2) | Fastest time: none | Fastest time (S): none | Fastest time (S+): none",
            PRIDGE_FLOOR,
            &[(3, "2 (+2)")],
        ),
        (
            "!be PolarBlunk wiki tiki",
            bestiary(117, 4),
            bestiary(120, 5),
            "Wiki Tiki data for **PolarBlunk** (Apple) k/d (kdr): **120** (+3)/**5** (+1) (**24.00**)",
            PRIDGE_BOTH,
            &[(3, "120 (+3)"), (4, "5 (+1)")],
        ),
        (
            "!be PolarBlunk wiki tiki",
            bestiary(0, 21),
            bestiary(0, 22),
            "Wiki Tiki data for **PolarBlunk** (Apple) k/d (kdr): **0**/**22** (+1)",
            PRIDGE_NO_KILLS,
            &[(3, "22 (+1)")],
        ),
    ];
    let gain = regex::Regex::new(r" \(\+[\d,]+\)").unwrap();
    for (command, before, now, post, rule, gained) in rows {
        let with_gain = shown(command, Some(&before), &now);
        assert_eq!(with_gain.post.lines().next(), Some(post));
        assert_eq!(with_gain.line, post.replace("**", ""));
        let without = gain.replace_all(&with_gain.line, "").into_owned();
        assert_eq!(shown(command, None, &now).line, without);
        let (_, mut parts) = drawn(&without).expect(command);
        for (at, part) in gained {
            parts[*at] = part.to_string();
        }
        assert_eq!(drawn(&with_gain.line), Some((rule, parts)), "{command}");
    }
}

#[test]
fn three_answers_show_their_gain_only_in_a_bridge_channel() {
    for (command, before, now, line, post, rule) in [
        (
            "!trophyfish PolarBlunk",
            trophy_fish(1_000, 0),
            trophy_fish(2_203, 1),
            "Trophy fish for PolarBlunk (Apple): Total: 2204 | Bronze: 1/18 | Silver: 0/18 | Gold: 1/18 | Diamond: 0/18",
            "Trophy fish for **PolarBlunk** (Apple): Total: **2204** (+1,204) | Bronze: 1/18 | Silver: 0/18 | Gold: 1/18 | Diamond: 0/18",
            Some(PRIDGE_TROPHY_FISH),
        ),
        (
            "!be PolarBlunk wiki tiki",
            bestiary(117, 0),
            bestiary(120, 0),
            "Wiki Tiki data for PolarBlunk (Apple) k/d (kdr): 120/0",
            "Wiki Tiki data for **PolarBlunk** (Apple) k/d (kdr): **120** (+3)/**0**\n-# Tier 15 of 15",
            Some(PRIDGE_NO_DEATHS),
        ),
        (
            "!collection PolarBlunk lotus",
            collected("LOTUS", 238_000),
            collected("LOTUS", 239_447),
            "Lotus data for PolarBlunk (Apple): 10/11 (239,447/250,000)",
            "Lotus data for **PolarBlunk** (Apple): **10**/11 (**239,447** (+1,447)/250,000)",
            Some(PRIDGE_NEXT_TIER),
        ),
    ] {
        let expected = Shown {
            line: line.into(),
            post: post.into(),
        };
        assert_eq!(shown(command, Some(&before), &now), expected);
        assert_eq!(drawn(line).map(|(rule, _)| rule), rule);
    }
}

// Two families are named Enderman, and the answer shows the one with more kills. A day ago, that was
// the other one.
#[test]
fn a_family_whose_name_two_have_counts_from_its_own_earlier_kills() {
    let endermen = |island: u64, end: u64, end_deaths: u64| {
        json!({"bestiary": {
            "kills": {"enderman_1": island, "enderman_45": end},
            "deaths": {"enderman_45": end_deaths},
        }})
    };
    let (before, now) = (endermen(5, 3, 1), endermen(5, 20, 3));
    let shown = shown("!be PolarBlunk enderman", Some(&before), &now);
    assert_eq!(
        shown.line,
        "Enderman (The End) data for PolarBlunk (Apple) k/d (kdr): 20 (+17)/3 (+2) (6.67)"
    );
}

#[test]
fn a_collection_at_its_last_tier_shows_its_gain_in_the_game_too() {
    let (before, now) = (
        collected("MITHRIL_ORE", 6_073_960),
        collected("MITHRIL_ORE", 6_075_164),
    );
    let shown = shown("!collection PolarBlunk mithril", Some(&before), &now);
    let post = "**PolarBlunk** (Apple) has **6,075,164** (+1,204) Mithril.";
    assert_eq!(shown.post, post);
    assert_eq!(shown.line, post.replace("**", ""));
    assert_eq!(drawn(&shown.line), None);
}

// Hypixel leaves out a collection that the player never started, and all of them while the API is off.
#[test]
fn a_new_collection_counts_from_0_only_when_the_record_has_other_ones() {
    let now = collected("MITHRIL_ORE", 6_075_164);
    for (before, expected) in [
        (collected("LOTUS", 5), "6,075,164 (+6,075,164)"),
        (json!({}), "6,075,164"),
    ] {
        assert_eq!(
            shown("!collection PolarBlunk mithril", Some(&before), &now).line,
            format!("PolarBlunk (Apple) has {expected} Mithril.")
        );
    }
}

// With each number at a billion or above, which is more than any player has.
#[test]
fn the_longest_line_has_room_for_its_gains_unless_pridge_cannot_draw_them() {
    const MANY: u64 = 1_234_567_890;
    let level_line = "SkyBlock level for {player} (Pomegranate): 12,345,678 | Total XP: 1,234,567,890 (+1,234,567,890) | XP for level 12,345,679: 10";
    let skill_line = "Fishing level for {player} (Pomegranate): 97.2 | Total XP: 1,234,567,890 (+1,234,567,890) | Overflow XP: 1,179,395,465";
    let class_line = "Mage level for {player} (Pomegranate): 53 | Total XP: 1,234,567,890 (+1,234,567,890) | Overflow XP: 664,758,250";
    let slayer_line = "Zombie slayer data for {player} (Pomegranate): Total XP: 1,234,567,890 (+1,234,567,890) | Tier kills: (1,234,567,890 | 0 | 0 | 0 | 0)";
    let floor_line = "M7 data for {player} (Pomegranate): Completions: 1,234,567,890 (+1,234,567,890) | Fastest time: none | Fastest time (S): none | Fastest time (S+): none";
    let family_line = "Wiki Tiki data for {player} (Pomegranate) k/d (kdr): 1234567890 (+1,234,567,890)/1234567890 (+1,234,567,890) (1.00)";
    let fish_line = "Trophy fish for {player} (Pomegranate): Total: 2469135780 (+2,469,135,780) | Bronze: 1/18 | Silver: 0/18 | Gold: 1/18 | Diamond: 0/18";
    let full_line = "{player} (Pomegranate) has 1,234,567,890 (+1,234,567,890) Mithril.";
    type Member<'a> = &'a dyn Fn(u64) -> Value;
    let rows: [(&str, Member, bool, &str); 8] = [
        ("!level {player}", &level, true, level_line),
        (
            "!skills {player} fishing",
            &|xp| skill("SKILL_FISHING", xp),
            true,
            skill_line,
        ),
        ("!catacombs {player} mage", &mage, true, class_line),
        (
            "!slayer {player} zombie",
            &|xp| zombies(xp, xp),
            true,
            slayer_line,
        ),
        (
            "!m7 {player}",
            &|runs| floors("master_catacombs", json!({"7": runs})),
            true,
            floor_line,
        ),
        (
            "!be {player} wiki tiki",
            &|count| bestiary(count, count),
            true,
            family_line,
        ),
        (
            "!trophyfish {player}",
            &|count| trophy_fish(count, count),
            false,
            fish_line,
        ),
        (
            "!collection {player} mithril",
            &|amount| collected("MITHRIL_ORE", amount),
            true,
            full_line,
        ),
    ];
    for (command, member, fits, line) in rows {
        shows_at_most(command, &member(0), &member(MANY), fits, line);
    }
}
