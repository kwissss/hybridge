use serde_json::{Value, json};

use super::skyblock_lookups::apple_with;
use super::*;

// The longest of the 21 names that Hypixel gives to profiles, as the list of the community wiki has
// them (hypixelskyblock.minecraft.wiki/w/Profile, read on 2026-12-29).
pub(super) const PROFILE: &str = "Pomegranate";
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
        "type": "WITHER_SKELETON",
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
pub(super) fn longest_item() -> Event {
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
