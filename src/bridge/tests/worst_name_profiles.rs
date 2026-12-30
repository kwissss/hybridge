// The rows of worst_names.rs for the commands that show a SkyBlock profile.
use serde_json::{Value, json};

use super::bestiary::families;
use super::board_lines::{DAY, gains};
use super::coleweight::{changed, coleweight};
use super::coleweight_top::guild_of_13_named;
use super::collections::collections;
use super::profiles::most_profiles;
use super::skyblock_lookups::apple_with;
use super::worst_names::{Asked, Row, members_of, types};
use super::*;

// The longest of the 21 names that Hypixel gives to profiles, as the list of the community wiki has
// them (hypixelskyblock.minecraft.wiki/w/Profile, read on 2026-12-29).
const PROFILE: &str = "Pomegranate";
pub(super) const PROFILE_ID: &str = "22222222-2222-2222-2222-222222222222";
const EXPERIENCE: u64 = 9_999_999_999;

fn set_longest_values(member: &mut Value) {
    member["leveling"]["experience"] = 99_999.into();
    member["player_data"]["experience"]["SKILL_FARMING"] = EXPERIENCE.into();
    let dungeons = &mut member["dungeons"];
    dungeons["secrets"] = 1_234_567.into();
    dungeons["dungeon_types"]["catacombs"]["experience"] = EXPERIENCE.into();
    for class in ["healer", "mage", "berserk", "archer", "tank"] {
        dungeons["player_classes"][class]["experience"] = EXPERIENCE.into();
    }
    let time = 86_399_000;
    dungeons["dungeon_types"]["master_catacombs"] = json!({
        "tier_completions": {"7": 1_234_567},
        "fastest_time": {"7": time},
        "fastest_time_s": {"7": time},
        "fastest_time_s_plus": {"7": time},
    });
    for slayer in ["zombie", "spider", "wolf", "enderman", "blaze", "vampire"] {
        let boss = &mut member["slayer"]["slayer_bosses"][slayer];
        boss["xp"] = 123_456_789.into();
        for tier in 0..5 {
            boss[format!("boss_kills_tier_{tier}")] = 123_456.into();
        }
    }
    member["bestiary"] = json!({
        "milestone": {"last_claimed_milestone": 1_234},
        "kills": {"wiki_tiki_400": 1_234_567, "drowned_captain_74": 1_234_567, "atoll_croaker_45": 123_456},
        "deaths": {"wiki_tiki_400": 1_234, "drowned_captain_74": 1_234, "atoll_croaker_45": 123_456},
    });
    for tier in ["none", "hot", "burning", "fiery", "infernal"] {
        member["nether_island_player_data"]["kuudra_completed_tiers"][tier] = 1_234_567.into();
    }
    for test in [
        "mob_kb",
        "wall_jump",
        "archer",
        "sword_swap",
        "snake",
        "lock_head",
        "fireball",
    ] {
        member["nether_island_player_data"]["dojo"][format!("dojo_points_{test}")] = 1_234.into();
    }
    let crimson_isle = &mut member["nether_island_player_data"];
    crimson_isle["selected_faction"] = "barbarians".into();
    crimson_isle["mages_reputation"] = (-1_234_567).into();
    crimson_isle["barbarians_reputation"] = (-1_234_567).into();
    member["pets_data"]["pets"] = json!([{
        "type": "FRACTURED_MONTEZUMA_SOUL",
        "exp": EXPERIENCE,
        "active": true,
        "tier": "VERY_SPECIAL",
        "heldItem": "UMBER_SAND",
    }]);
    member["trophy_fish"] = json!({
        "blobfish_bronze": 123_456_789,
        "blobfish_silver": 1,
        "blobfish_gold": 1,
        "blobfish_diamond": 1,
    });
    for kind in member["currencies"]["essence"]
        .as_object_mut()
        .unwrap()
        .values_mut()
    {
        kind["current"] = 9_999_999.into();
    }
    member["currencies"]["coin_purse"] = 999_900_000_000_u64.into();
    member["profile"]["bank_account"] = 999_900_000_000_u64.into();
    member["inventory"] = json!({"inv_contents": {"type": 0, "data": "H4sI"}});
    member["mining_core"] = json!({
        "powder_mithril": 999_900_000_000_u64,
        "powder_gemstone": 999_900_000_000_u64,
        "powder_glacite": 999_900_000_000_u64,
    });
    for crystal in ["jade", "amber", "amethyst", "sapphire", "topaz"] {
        member["mining_core"]["crystals"][format!("{crystal}_crystal")] =
            json!({"total_placed": 1_234_567});
    }
    // The day of wall(0).
    member["mining_core"]["daily_ores_mined_day"] = 19_675.into();
    member["mining_core"]["daily_ores_mined"] = 123_456_789.into();
    member["player_stats"]["pets"]["milestone"]["ores_mined"] = 9_999_999_999_u64.into();
    member["skill_tree"] = json!({
        "experience": {"mining": 847_000, "foraging": 347_000},
        "nodes": {
            "mining": {"core_of_the_mountain": 10},
            "foraging": {"center_of_the_forest": 10},
        },
        "selected_ability": {"mining": "mining_speed_boost"},
    });
    member["glacite_player_data"] = json!({
        "corpses_looted": {
            "lapis": 1_234_567, "umber": 1_234_567, "tungsten": 1_234_567, "vanguard": 1_234_567,
        },
        "mineshafts_entered": 1_234_567,
        "fossils_donated": [],
        "fossil_dust": 1_234_567_890,
    });
    // The item with the longest name, in each of the 7 slots.
    for slot in ["1", "2", "3", "4", "5", "6", "7"] {
        member["forge"]["forge_processes"]["forge_1"][slot] =
            json!({"id": "CRYSTAL_HOLLOWS_TRAVEL_SCROLL", "startTime": 1_699_999_000_000_u64});
    }
    member["player_stats"]["deaths"] = json!({
        "total": 1_234_567,
        "charging_mushroom_cow": 123_456,
        "voidling_extremist": 123_456,
        "gaia_construct": 123_456,
        "zealot_bruiser": 123_456,
        "wither_skeleton": 123_456,
    });
    member["player_stats"]["items_fished"] = json!({
        "total": 1_234_567, "treasure": 1_234_567, "large_treasure": 1_234_567, "outstanding": 1_234_567,
        "trophy_frog": 1_234_567,
    });
    member["player_stats"]["pets"]["milestone"]["sea_creatures_killed"] = 1_234_567.into();
    let minions: Vec<String> = (0..1_234).map(|tier| format!("SLIME_{tier}")).collect();
    member["player_data"]["crafted_generators"] = minions.into();
    member["safari"] = json!({
        "biome_captures": {
            "cavern": 1_234_567, "forest": 1_234_567, "icy": 1_234_567, "haunted": 1_234_567,
        },
        "total_captured_sparkling_critters": 1_234_567,
    });
    member["collection"] = json!({"LOTUS": 249_999, "MITHRIL_ORE": EXPERIENCE});
    member["inventory"]["sacks_counts"] = json!({"UMBER_SAND": EXPERIENCE});
}

// A name of 80 characters, the longest that the bridge takes from the list of items.
fn longest_item() -> Event {
    let name = format!("{}Umber Sand", "Enchanted ".repeat(7));
    fetched(Fetch::ItemNames, &json!([["UMBER_SAND", name]]).to_string())
}

pub(super) fn profiles() -> Event {
    let mut body: Value = serde_json::from_str(&apple_with(set_longest_values)).unwrap();
    let apple = &mut body["profiles"][1];
    apple["cute_name"] = PROFILE.into();
    apple["profile_id"] = PROFILE_ID.into();
    apple["banking"]["balance"] = 999_900_000_000_u64.into();
    apple["community_upgrades"]["upgrade_states"] = json!([{"upgrade": "minion_slots", "tier": 5}]);
    fetched(Fetch::Profiles(POLARBLUNK), &body.to_string())
}

// The player has the profile of PolarBlunk.
pub(super) fn asks(player: &str, command: &str, answers: Vec<Event>) -> Asked {
    let kept = Kept {
        player_names: vec![PlayerName {
            uuid: POLARBLUNK,
            name: player.into(),
            at: wall(0),
        }],
        ..Kept::default()
    };
    let (core, now) = settled_core_with(kept);
    let question = types(player, &command.replace("{player}", player));
    let events = std::iter::once(question).chain(answers).collect();
    (core, now, events)
}

fn lookup(player: &str, command: &str) -> Asked {
    asks(player, command, vec![profiles()])
}

fn networth(player: &str) -> Asked {
    let museum = Fetch::Museum(ProfileId::parse(PROFILE_ID).unwrap());
    let answers = vec![
        profiles(),
        fetched(Fetch::NetworthPrices, ""),
        fetched(Fetch::NetworthItems, ""),
        fetched_with_limit(museum, 500, "", None),
        Event::NetworthCalculated {
            player: POLARBLUNK,
            profile: PROFILE.into(),
            total: Ok(999_900_000_000.0),
        },
    ];
    asks(player, "!networth", answers)
}

// The players 9 to 12 were in the last run, which ended 23 hours and 59 minutes ago.
fn last_run(player: &str, run: Value, role: &str) -> Asked {
    let name = members_of(player);
    let team: Vec<Value> = (9..=12)
        .rev()
        .map(|index| {
            let display_name = format!("§6{}§f: {role}", name(index));
            json!({"player_uuid": format!("{index:032x}"), "display_name": display_name})
        })
        .collect();
    let mut run = run;
    run["completion_ts"] = (unix(wall(0)) - 86_340).saturating_mul(1000).into();
    run["participants"] = team.into();
    let profiles = apple_with(|member| member["dungeons"]["treasures"]["runs"] = json!([run]));
    let profiles = profiles.replace("\"Apple\"", &format!("\"{PROFILE}\""));
    asks(
        player,
        "!lastrun",
        vec![fetched(Fetch::Profiles(POLARBLUNK), &profiles)],
    )
}

fn own_coleweight(player: &str) -> Asked {
    let mut uuid = None;
    let (core, now) = guild_of_13_named(members_of(player), |members, kept| {
        kept.coleweight.gains = gains(members, wall(0) - DAY * 7);
        uuid = members.last().copied();
    });
    let body = changed(|body| {
        body["profile"] = PROFILE.into();
        body["coleweight"] = 123_456.78.into();
        body["rank"] = 1_234_567.into();
        body["percentile"] = 99.99.into();
    });
    let answer = fetched(coleweight(uuid.unwrap()), &body);
    (core, now, vec![types(player, "!cw"), answer])
}

pub(super) const PROFILE_ROWS: &[Row] = &[
    (
        "level",
        |player| lookup(player, "!level"),
        &[
            "SkyBlock level for {player} (Pomegranate): 999 | Total XP: 99,999 | XP for level 1,000: 1",
        ],
    ),
    (
        "profiles",
        |player| {
            let answer = fetched(Fetch::Profiles(POLARBLUNK), &most_profiles());
            asks(player, "!profiles", vec![answer])
        },
        &[
            "{player} has Pomegranate 999 (selected, Ironman), Strawberry 998 (Stranded), Watermelon 997 (Stranded), Blueberry 996 (Stranded), Pineapple 995 (Stranded), Raspberry 994 (Bingo)",
        ],
    ),
    (
        "level",
        |player| lookup(player, "!level {player} zucchini"),
        &["{player} has no profile Zucchini, only Pomegranate"],
    ),
    (
        "skills",
        |player| lookup(player, "!skills"),
        &[
            "{player} (Pomegranate) skill average 55.7, Farming 60, Mining 60, Combat 60, Foraging 57, Fishing 50, Enchanting 60, Alchemy 50, Carpentry 50, Taming 60, Hunting 50",
        ],
    ),
    (
        "skills",
        |player| lookup(player, "!skills {player} farming"),
        &[
            "Farming level for {player} (Pomegranate): 128.2 | Total XP: 9,999,999,999 | Overflow XP: 9,888,327,574",
        ],
    ),
    (
        "catacombs",
        |player| lookup(player, "!catacombs"),
        &[
            "{player} (Pomegranate) Catacombs 50, 1,234,567 secrets, class average 50.0, Healer 50, Mage 50, Berserk 50, Archer 50, Tank 50",
        ],
    ),
    (
        "catacombs",
        |player| lookup(player, "!catacombs {player} berserk"),
        &[
            "Berserk level for {player} (Pomegranate): 50 | Total XP: 9,999,999,999 | Overflow XP: 9,430,190,359",
        ],
    ),
    (
        "slayer",
        |player| lookup(player, "!slayer"),
        &[
            "{player} (Pomegranate) slayers, Zombie 9 (123.5M XP), Spider 9 (123.5M XP), Wolf 9 (123.5M XP), Enderman 9 (123.5M XP), Blaze 9 (123.5M XP), Vampire 5 (123.5M XP)",
        ],
    ),
    (
        "slayer",
        |player| lookup(player, "!slayer {player} enderman"),
        &[
            "Enderman slayer data for {player} (Pomegranate): Total XP: 123,456,789 | Tier kills: (123,456 | 123,456 | 123,456 | 123,456 | 123,456)",
        ],
    ),
    (
        "bestiary",
        |player| lookup(player, "!bestiary"),
        &["{player} (Pomegranate) bestiary milestone 1,234, counting claimed rewards"],
    ),
    (
        "bestiary",
        |player| {
            asks(
                player,
                "!bestiary {player} wiki tiki",
                vec![families(), profiles()],
            )
        },
        &["Wiki Tiki data for {player} (Pomegranate) k/d (kdr): 1234567/1234 (1000.46)"],
    ),
    (
        "bestiary",
        |player| {
            asks(
                player,
                "!bestiary {player} lotus atoll",
                vec![families(), profiles()],
            )
        },
        &[
            "Lotus Atoll bestiary for {player} (Pomegranate) k/d (kdr): Drowned Captain 1234567/1234 (1000.46) Atoll Croaker 123456/123456 (1.00)",
        ],
    ),
    (
        "floor",
        |player| lookup(player, "!m7"),
        &[
            "M7 data for {player} (Pomegranate): Completions: 1,234,567 | Fastest time: 23h 59m | Fastest time (S): 23h 59m | Fastest time (S+): 23h 59m",
        ],
    ),
    (
        "kuudra",
        |player| lookup(player, "!kuudra"),
        &[
            "{player} (Pomegranate) Kuudra runs, Basic 1,234,567, Hot 1,234,567, Burning 1,234,567, Fiery 1,234,567, Infernal 1,234,567",
        ],
    ),
    (
        "lastrun",
        |player| {
            let run = json!({
                "type": "DUNGEON", "dungeon_type": "master_catacombs", "dungeon_tier": 7,
            });
            last_run(player, run, "§eBerserk§b (§e50§b)")
        },
        &[
            "{player} (Pomegranate) ran M7 with {12} (Berserk 50), {11} (Berserk 50), {10} (Berserk 50), {9} (Berserk 50), 23h 59m ago",
        ],
    ),
    (
        "lastrun",
        |player| {
            let run = json!({"type": "KUUDRA", "tier_id": "INFERNAL"});
            last_run(player, run, "§cCrowd Control")
        },
        &[
            "{player} (Pomegranate) ran Infernal Kuudra with {12} (Crowd Control), {11} (Crowd Control), {10} (Crowd Control), {9} (Crowd Control), 23h 59m ago",
        ],
    ),
    (
        "trophyfish",
        |player| lookup(player, "!trophyfish"),
        &[
            "Trophy fish for {player} (Pomegranate): Total: 123456792 | Bronze: 1/18 | Silver: 1/18 | Gold: 1/18 | Diamond: 1/18",
        ],
    ),
    (
        "essence",
        |player| lookup(player, "!essence"),
        &[
            "{player} (Pomegranate) essence, ",
            "Undead 9,999,999",
            "Crimson 9,999,999",
            "Wither 9,999,999",
            "Safari 9,999,999",
            "Ice 9,999,999",
            "Diamond 9,999,999",
            "Gold 9,999,999",
            "Spider 9,999,999",
            "Dragon 9,999,999",
        ],
    ),
    (
        "purse",
        |player| lookup(player, "!purse"),
        &["{player} (Pomegranate) purse 999.9B coins, bank 999.9B, personal bank 999.9B"],
    ),
    (
        "networth",
        networth,
        &[
            "{player} (Pomegranate) networth 999.9B, purse 999.9B, bank 999.9B, personal bank 999.9B, museum not available",
        ],
    ),
    (
        "collection",
        |player| {
            asks(
                player,
                "!collection {player} lotus",
                vec![collections(), profiles()],
            )
        },
        &["Lotus data for {player} (Pomegranate): 10/11 (249,999/250,000)"],
    ),
    (
        "collection",
        |player| {
            asks(
                player,
                "!collection {player} mithril",
                vec![collections(), profiles()],
            )
        },
        &["{player} (Pomegranate) has 9,999,999,999 Mithril."],
    ),
    (
        "sack",
        |player| {
            asks(
                player,
                "!sack {player} umber",
                vec![longest_item(), profiles()],
            )
        },
        &[
            "{player} (Pomegranate) has 9,999,999,999 Enchanted Enchanted Enchanted Enchanted Enchanted Enchanted Enchanted Umber Sand in sacks.",
        ],
    ),
    (
        "deaths",
        |player| lookup(player, "!deaths"),
        &[
            "{player} (Pomegranate) died 1,234,567 times, Charging Mushroom Cow 123,456, Voidling Extremist 123,456, Gaia Construct 123,456, Zealot Bruiser 123,456, Wither Skeleton 123,456",
        ],
    ),
    (
        "pet",
        |player| asks(player, "!pet", vec![longest_item(), profiles()]),
        &[
            "{player} (Pomegranate) has a level 100 Very Special Fractured Montezuma Soul out (5,386 with overflow), with an Enchanted Enchanted Enchanted Enchanted Enchanted Enchanted Enchanted Umber Sand.",
        ],
    ),
    (
        "dojo",
        |player| lookup(player, "!dojo"),
        &[
            "{player} (Pomegranate) Dojo total 8,638, Force 1,234, Stamina 1,234, Mastery 1,234, Discipline 1,234, Swiftness 1,234, Control 1,234, Tenacity 1,234",
        ],
    ),
    (
        "faction",
        |player| lookup(player, "!faction"),
        &[
            "{player} (Pomegranate) is with the Barbarians, Mage reputation -1,234,567, Barbarian reputation -1,234,567.",
        ],
    ),
    (
        "fishing",
        |player| lookup(player, "!fishing"),
        &[
            "{player} (Pomegranate) 1,234,567 catches, 1,234,567 sea creatures, 1,234,567 good catches, 1,234,567 great catches, 1,234,567 outstanding catches, 1,234,567 trophy frogs",
        ],
    ),
    (
        "minions",
        |player| lookup(player, "!minions"),
        &["{player} (Pomegranate) 1,234 unique minions, 5 bought slots"],
    ),
    (
        "safari",
        |player| lookup(player, "!safari"),
        &[
            "{player} (Pomegranate) 4,938,268 critters, Cavern 1,234,567, Forest 1,234,567, Icy 1,234,567, Haunted 1,234,567, 1,234,567 sparkling",
        ],
    ),
    (
        "powder",
        |player| lookup(player, "!powder"),
        &["{player} (Pomegranate) total powder, Mithril 999.9B, Gemstone 999.9B, Glacite 999.9B"],
    ),
    (
        "hotm",
        |player| lookup(player, "!hotm"),
        &[
            "{player} (Pomegranate) HotM 9, 400,000 XP to level 10, Core of the Mountain 10, Mining Speed Boost",
        ],
    ),
    (
        "nucleus",
        |player| lookup(player, "!nucleus"),
        &["{player} (Pomegranate) 1,234,567 Crystal Nucleus runs"],
    ),
    (
        "corpses",
        |player| lookup(player, "!corpses"),
        &[
            "{player} (Pomegranate) 4,938,268 corpses, Lapis 1,234,567, Umber 1,234,567, Tungsten 1,234,567, Vanguard 1,234,567, from 1,234,567 mineshafts",
        ],
    ),
    (
        "ores",
        |player| lookup(player, "!ores"),
        &["{player} (Pomegranate) 9,999,999,999 ores mined, 123,456,789 today"],
    ),
    (
        "fossils",
        |player| lookup(player, "!fossils"),
        &[
            "{player} (Pomegranate) 0 of 8 fossils donated, missing Helix, Claw, Clubbed, Footprint, Spine, Tusk, Ugly, and Webbed, 1,234,567,890 dust",
        ],
    ),
    (
        "hotf",
        |player| lookup(player, "!hotf"),
        &["{player} (Pomegranate) HotF 7, 200,000 XP to level 8, Center of the Forest 10"],
    ),
    (
        "forge",
        |player| {
            let no_election = fetched_with_limit(Fetch::Election, 503, "", None);
            asks(player, "!forge", vec![no_election, profiles()])
        },
        &[
            "{player} (Pomegranate) forge, Travel Scroll to the Crystal Hollows in at most 9h 43m, Travel Scroll to the Crystal Hollows in at most 9h 43m, ",
            ", and ",
            " more",
        ],
    ),
    (
        "coleweight",
        own_coleweight,
        &[
            "{player} (Pomegranate) has 123,457 coleweight (#1,234,567, top 99.99%), +130,003.25 in 7 days.",
        ],
    ),
];
