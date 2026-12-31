// The lookup of the pet that a player has out. The profiles are written by hand.
use serde_json::{Value, json};

use super::answer_ages::polarblunk_profiles;
use super::bestiary::answered;
use super::fun::steve_types;
use super::live_answers::{from_both, told};
use super::lookups::answers;
use super::profiles::{body, profile, selected};
use super::*;
use crate::bridge::commands::pet_levels::{LEVELS, RARITY_OFFSETS, SPECIAL_LEVELS};

const NETWORTH_PETS: &str = include_str!("../../../assets/skyhelper-networth/constants/pets.js");

// Written by hand, as the API adapter gives the list to the core.
const ITEMS: &str = r#"[
    ["DWARF_TURTLE_SHELMET", "Dwarf Turtle Shelmet"],
    ["PET_ITEM_EXP_SHARE", "Exp Share"],
    ["PET_ITEM_TIER_BOOST", "Tier Boost"]
]"#;

const NO_PET: &str = "PolarBlunk (Apple) has no pet out.";
const NONE: &str = "no pet with that name";

fn items() -> Event {
    fetched(Fetch::ItemNames, ITEMS)
}

fn no_items() -> Event {
    fetched_with_limit(Fetch::ItemNames, 503, "<html>", None)
}

fn pet(kind: &str, tier: &str, exp: f64, held: Value) -> Value {
    json!({
        "type": kind,
        "exp": exp,
        "active": true,
        "tier": tier,
        "heldItem": held,
        "candyUsed": 0,
        "skin": null,
    })
}

fn with_pets(pets: Value) -> Value {
    json!({"pets_data": {"pets": pets}})
}

// The line in the game and the text in the bridge channel, which are the same for a command from
// the game and from Discord.
fn shown(member: Value, list: fn() -> Event) -> (String, String) {
    let [in_game, on_discord] = from_both("!pet PolarBlunk").map(|asks| {
        let (mut core, now) = settled_core_with(knows_steve());
        let profiles = polarblunk_profiles(member.clone());
        let (actions, _) = answered(&mut core, asks, now, &profiles, list);
        let (line, post) = told(shown_over_time(&mut core, actions, now));
        (line.strip_prefix("gc ").expect(&line).into(), post)
    });
    assert_eq!(in_game, on_discord);
    in_game
}

fn line_of(pet: Value) -> String {
    shown(with_pets(json!([pet])), items).0
}

#[test]
fn pet_shows_the_pet_that_is_out_with_its_held_item() {
    let mut away = pet("SCATHA", "RARE", 5.0, json!("PET_ITEM_EXP_SHARE"));
    away["active"] = false.into();
    let tiger = pet(
        "TIGER",
        "LEGENDARY",
        9_000_000.5,
        json!("DWARF_TURTLE_SHELMET"),
    );
    let (line, post) = shown(with_pets(json!([away, tiger])), items);
    assert_eq!(
        line,
        "PolarBlunk (Apple) has a level 86 Legendary Tiger out, with a Dwarf Turtle Shelmet."
    );
    assert_eq!(
        post,
        "**PolarBlunk** (Apple) has a level **86 Legendary Tiger** out, with a Dwarf Turtle Shelmet."
    );
}

#[test]
fn the_level_with_overflow_shows_beside_the_level_of_the_game() {
    let tiger = pet(
        "TIGER",
        "LEGENDARY",
        40_000_000.0,
        json!("PET_ITEM_EXP_SHARE"),
    );
    let (line, post) = shown(with_pets(json!([tiger])), items);
    assert_eq!(
        line,
        "PolarBlunk (Apple) has a level 100 Legendary Tiger out (107 with overflow), with an Exp Share."
    );
    assert_eq!(
        post,
        "**PolarBlunk** (Apple) has a level **100 Legendary Tiger** out (**107** with overflow), with an Exp Share."
    );
}

#[test]
fn a_held_item_shows_only_with_a_name_in_the_list_of_items() {
    let bare = "PolarBlunk (Apple) has a level 1 Common Black Cat out.";
    for (held, list, expected) in [
        (
            json!("PET_ITEM_EXP_SHARE"),
            items as fn() -> Event,
            "PolarBlunk (Apple) has a level 1 Common Black Cat out, with an Exp Share.",
        ),
        (json!(null), items, bare),
        (json!("PET_ITEM_UNHEARD_OF"), items, bare),
        (json!("PET_ITEM_EXP_SHARE"), no_items, bare),
    ] {
        let member = with_pets(json!([pet("BLACK_CAT", "COMMON", 0.0, held.clone())]));
        assert_eq!(shown(member, list).0, expected, "{held}");
    }
}

#[test]
fn a_profile_without_an_active_pet_has_no_pet_out() {
    let mut away = pet("TIGER", "LEGENDARY", 5.0, json!(null));
    away["active"] = false.into();
    for member in [json!({}), with_pets(json!([])), with_pets(json!([away]))] {
        assert_eq!(shown(member, items), (NO_PET.into(), NO_PET.into()));
    }
}

// The XP are sums over `LEVELS` of pets.js, worked out apart from the code: 99 levels of a legendary
// pet cost 25,353,230 XP, and 199 levels cost 214,023,230.
#[test]
fn the_level_of_a_pet_follows_its_rarity_and_goes_on_above_the_last_one() {
    for (kind, tier, exp, expected) in [
        ("TIGER", "LEGENDARY", 573_729.9, "49 Legendary Tiger out"),
        ("TIGER", "LEGENDARY", 573_730.0, "50 Legendary Tiger out"),
        ("TIGER", "LEGENDARY", 625_929.0, "50 Legendary Tiger out"),
        ("TIGER", "LEGENDARY", 625_930.0, "51 Legendary Tiger out"),
        ("TIGER", "EPIC", 402_999.0, "49 Epic Tiger out"),
        ("TIGER", "EPIC", 403_000.0, "50 Epic Tiger out"),
        ("TIGER", "EPIC", 441_199.0, "50 Epic Tiger out"),
        ("TIGER", "LEGENDARY", 25_353_229.0, "99 Legendary Tiger out"),
        (
            "TIGER",
            "LEGENDARY",
            25_353_230.0,
            "100 Legendary Tiger out",
        ),
        (
            "TIGER",
            "LEGENDARY",
            27_239_929.0,
            "100 Legendary Tiger out",
        ),
        (
            "TIGER",
            "LEGENDARY",
            27_239_930.0,
            "100 Legendary Tiger out (101 with overflow)",
        ),
        (
            "TIGER",
            "LEGENDARY",
            40_000_000.0,
            "100 Legendary Tiger out (107 with overflow)",
        ),
        ("TIGER", "COMMON", 5_624_785.0, "100 Common Tiger out"),
        (
            "TIGER",
            "COMMON",
            6_775_884.0,
            "100 Common Tiger out (102 with overflow)",
        ),
        (
            "TIGER",
            "COMMON",
            6_775_885.0,
            "100 Common Tiger out (103 with overflow)",
        ),
        (
            "PHOENIX",
            "VERY_SPECIAL",
            573_730.0,
            "50 Very Special Phoenix out",
        ),
        (
            "GOLDEN_DRAGON",
            "LEGENDARY",
            119_688_230.0,
            "150 Legendary Golden Dragon out",
        ),
        (
            "GOLDEN_DRAGON",
            "LEGENDARY",
            214_023_229.0,
            "199 Legendary Golden Dragon out",
        ),
        (
            "GOLDEN_DRAGON",
            "LEGENDARY",
            223_456_730.0,
            "200 Legendary Golden Dragon out (205 with overflow)",
        ),
        (
            "GOLDEN_DRAGON",
            "LEGENDARY",
            2_164_871_030.0,
            "200 Legendary Golden Dragon out (1,234 with overflow)",
        ),
    ] {
        let line = line_of(pet(kind, tier, exp, json!(null)));
        let expected = format!("PolarBlunk (Apple) has a level {expected}.");
        assert_eq!(line, expected, "{exp}");
    }
}

// Every rarity of the Bingo Pet needs the XP of a common one. A Tier Boost raises no other pet to
// Mythic, and a boosted Mythic pet stays Mythic
// (hypixelskyblock.minecraft.wiki, pages Bingo Pet and Tier Boost, read on 2026-12-30).
#[test]
fn a_tier_boost_raises_the_rarity_also_for_the_level_and_only_a_bingo_pet_to_mythic() {
    for (kind, tier, exp, expected) in [
        ("TIGER", "EPIC", 573_730.0, "50 Legendary Tiger"),
        ("TIGER", "COMMON", 157_720.0, "50 Uncommon Tiger"),
        ("TIGER", "LEGENDARY", 573_730.0, "50 Legendary Tiger"),
        ("BINGO", "LEGENDARY", 89_285.0, "50 Mythic Bingo"),
        ("TIGER", "MYTHIC", 573_730.0, "50 Mythic Tiger"),
    ] {
        let line = line_of(pet(kind, tier, exp, json!("PET_ITEM_TIER_BOOST")));
        let expected = format!("PolarBlunk (Apple) has a level {expected} out, with a Tier Boost.");
        assert_eq!(line, expected);
    }
}

#[test]
fn every_rarity_of_the_bingo_pet_levels_as_a_common_one() {
    let line = line_of(pet("BINGO", "LEGENDARY", 89_285.0, json!(null)));
    assert_eq!(
        line,
        "PolarBlunk (Apple) has a level 50 Legendary Bingo out."
    );
}

#[test]
fn pet_takes_a_profile_name() {
    let with_pet = |mut profile: Value, kind: &str| {
        profile["members"][POLARBLUNK.as_str()]["pets_data"] =
            json!({"pets": [pet(kind, "COMMON", 0.0, json!(null))]});
        profile
    };
    let profiles = body(&[
        with_pet(selected(profile("Apple", 312)), "TIGER"),
        with_pet(profile("Pear", 400), "BEE"),
    ]);
    for (command, expected) in [
        (
            "!pet PolarBlunk",
            "PolarBlunk (Apple) has a level 1 Common Tiger out.",
        ),
        (
            "!pet PolarBlunk pear",
            "PolarBlunk (Pear) has a level 1 Common Bee out.",
        ),
    ] {
        let (mut core, now) = settled_core_with(knows_steve());
        let (actions, _) = answered(&mut core, steve_types(command), now, &profiles, items);
        assert_eq!(answers(&mut core, actions, now), [gc(expected)]);
    }
}

fn away(kind: &str, tier: &str, exp: f64) -> Value {
    let mut pet = pet(kind, tier, exp, json!(null));
    pet["active"] = false.into();
    pet
}

fn assert_finds(pets: Value, rows: &[(&str, &str)]) {
    let profiles = polarblunk_profiles(with_pets(pets));
    for (typed, expected) in rows {
        let (mut core, now) = settled_core_with(knows_steve());
        let asks = steve_types(&format!("!pet PolarBlunk {typed}"));
        let (actions, _) = answered(&mut core, asks, now, &profiles, items);
        let expected = gc(&format!("PolarBlunk (Apple) has {expected}."));
        assert_eq!(answers(&mut core, actions, now), [expected], "{typed}");
    }
}

#[test]
fn a_named_pet_shows_the_best_one_that_the_player_owns() {
    let pets = json!([
        pet("TIGER", "LEGENDARY", 573_730.0, json!("PET_ITEM_EXP_SHARE")),
        away("GOLDEN_DRAGON", "LEGENDARY", 119_688_230.0),
        away("GOLDEN_DRAGON", "LEGENDARY", 0.0),
        away("ENDER_DRAGON", "EPIC", 0.0),
        away("SKELETON", "EPIC", 0.0),
        // both have the last level of the game, and the Epic one has more overflow
        away("BEE", "EPIC", 30_000_000.0),
        away("BEE", "LEGENDARY", 25_353_230.0),
        away("TYRANNOSAURUS", "EPIC", 0.0),
    ]);
    let tiger = "a level 50 Legendary Tiger out, with an Exp Share";
    let golden = "a level 150 Legendary Golden Dragon";
    let rows = [
        ("golden dragon", golden),
        ("GoldenDragon", golden),
        ("golden dragon apple x7f ....", golden),
        ("ender dragon", "a level 1 Epic Ender Dragon"),
        ("t-rex", "a level 1 Epic T-Rex"),
        ("tyrannosaurus", "a level 1 Epic T-Rex"),
        ("tiger", tiger),
        ("....", tiger),
        ("bee", "a level 100 Legendary Bee"),
        ("skeleton", "a level 1 Epic Skeleton"),
        ("skeleton x7f", "a level 1 Epic Skeleton"),
        // the whole name is another pet
        ("skeleton horse", NONE),
        ("skeleton horse x7f", NONE),
    ];
    assert_finds(pets, &rows);
}

#[test]
fn a_part_of_a_name_finds_the_pet() {
    let pets = json!([
        away("FLYING_FISH", "RARE", 0.0),
        away("ENDER_DRAGON", "LEGENDARY", 573_730.0),
        away("GOLDEN_DRAGON", "LEGENDARY", 0.0),
        away("PIGMAN", "EPIC", 0.0),
    ]);
    let flying = "a level 1 Rare Flying Fish";
    let rows = [
        ("flying", flying),
        ("flying x7f", flying),
        ("gold drag", "a level 1 Legendary Golden Dragon"),
        // both names have it, and the Ender Dragon has the higher level
        ("dragon", "a level 50 Legendary Ender Dragon"),
        ("pigm", "a level 1 Epic Pigman"),
        ("... unicorn", NONE),
    ];
    assert_finds(pets, &rows);
}

#[test]
fn a_name_that_starts_with_the_typed_word_comes_before_a_higher_level() {
    let pets = json!([
        away("MITHRIL_GOLEM", "LEGENDARY", 573_730.0),
        away("GOLDEN_DRAGON", "LEGENDARY", 0.0),
        away("GOLEM", "EPIC", 0.0),
    ]);
    let rows = [
        ("go", "a level 1 Legendary Golden Dragon"),
        ("golem", "a level 50 Legendary Mithril Golem"),
        ("golem 7", "a level 50 Legendary Mithril Golem"),
    ];
    assert_finds(pets, &rows);
}

#[test]
fn a_whole_name_comes_before_a_part_of_a_name_with_a_higher_level() {
    let pets = json!([
        away("SKELETON", "EPIC", 0.0),
        away("SKELETON_HORSE", "LEGENDARY", 573_730.0),
    ]);
    let horse = "a level 50 Legendary Skeleton Horse";
    let rows = [
        ("skeleton", "a level 1 Epic Skeleton"),
        ("skeleton x7f", "a level 1 Epic Skeleton"),
        ("skeleton horse", horse),
        ("skeleton ho", horse),
        ("skel", horse),
    ];
    assert_finds(pets, &rows);
}

#[test]
fn the_whole_name_of_a_pet_finds_no_other_pet() {
    for (owned, typed, expected) in [
        ("SKELETON", "skeleton x7f", "a level 1 Epic Skeleton"),
        ("SKELETON", "skeleton horse", NONE),
        ("SKELETON", "skeleton horse x7f", NONE),
        ("SKELETON_HORSE", "skeleton", NONE),
        ("WITHER_SKELETON", "skeleton x7f", NONE),
        ("SKELETON_HORSE", "horse", NONE),
        ("PIGMAN", "pig", NONE),
        ("GRANDMA_WOLF", "wolf", NONE),
        ("ENDERMAN", "ender dragon", NONE),
        ("GOLDEN_DRAGON", "gold golem", NONE),
        ("TIGER", "t rex", NONE),
        ("FROG", "fr wisp", NONE),
        ("GLACITE_GOLEM", "glac wisp", NONE),
        ("GRIFFIN", "gr wolf", NONE),
        ("RABBIT", "r ferret", NONE),
    ] {
        let pets = json!([away(owned, "EPIC", 0.0)]);
        assert_finds(pets, &[(typed, expected)]);
    }
}

#[test]
fn a_part_of_the_name_of_a_pet_finds_no_pet_that_only_its_first_word_fits() {
    let enderman = "a level 1 Epic Enderman";
    for (owned, typed, expected) in [
        ("ENDERMAN", "ender drag", NONE),
        ("ENDERMAN", "ender drag x7f", NONE),
        ("ENDERMAN", "ender drag ....", NONE),
        ("ENDERMAN", "ender", enderman),
        ("ENDERMAN", "ender x7f", enderman),
        (
            "ENDER_DRAGON",
            "ender drag x7f",
            "a level 1 Epic Ender Dragon",
        ),
        ("SKELETON", "skeleton hor", NONE),
        ("SKELETON", "skeleton horses", NONE),
        ("SKELETON", "skeleton apple", "a level 1 Epic Skeleton"),
        ("GOLDEN_DRAGON", "gold gol", NONE),
    ] {
        let pets = json!([away(owned, "EPIC", 0.0)]);
        assert_finds(pets, &[(typed, expected)]);
    }
}

#[test]
fn a_pet_shows_its_name_in_the_game() {
    for (kind, typed, name) in [
        ("TYRANNOSAURUS", "t-rex", "T-Rex"),
        ("TYRANNOSAURUS", "trex", "T-Rex"),
        ("GOLEM", "iron golem", "Iron Golem"),
        ("FRACTURED_MONTEZUMA_SOUL", "montezuma", "Montezuma"),
        (
            "FRACTURED_MONTEZUMA_SOUL",
            "FRACTURED_MONTEZUMA_SOUL",
            "Montezuma",
        ),
    ] {
        let expected = format!("a level 1 Rare {name}");
        assert_finds(json!([away(kind, "RARE", 0.0)]), &[(typed, &expected)]);
        assert_eq!(
            line_of(pet(kind, "RARE", 0.0, json!(null))),
            format!("PolarBlunk (Apple) has {expected} out.")
        );
    }
}

#[test]
fn without_an_api_key_pet_asks_for_no_list_of_items() {
    let (mut core, now) = settled_core_with((settings().with_lookups(false), knows_steve()));
    let command = steve_types("!pet PolarBlunk");
    let (actions, requests) = answered(&mut core, command, now, "", items);
    assert_eq!(requests, []);
    let text = "Lookups need a Hypixel key. The person who hosts the bridge can set one.";
    assert_eq!(answers(&mut core, actions, now), [gc(text)]);
}

// The text between the braces or brackets of one constant of pets.js, split at the commas.
fn entries(constant: &str, close: &str) -> Vec<&'static str> {
    let (_, rest) = (NETWORTH_PETS.split_once(&format!("const {constant} = "))).expect(constant);
    let (inside, _) = rest[1..].split_once(close).expect(constant);
    (inside.split(','))
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .collect()
}

fn numbers(constant: &str) -> Vec<(&'static str, usize)> {
    (entries(constant, "}").into_iter())
        .map(|entry| {
            let (name, number) = entry.split_once(": ").expect(entry);
            (name, number.parse().expect(entry))
        })
        .collect()
}

#[test]
fn the_numbers_of_the_pet_levels_are_the_ones_of_the_networth() {
    let levels: Vec<u64> = (entries("LEVELS", "]").into_iter())
        .map(|entry| entry.parse().expect(entry))
        .collect();
    assert_eq!(LEVELS.to_vec(), levels);
    assert_eq!(RARITY_OFFSETS.to_vec(), numbers("RARITY_OFFSET"));
    assert_eq!(SPECIAL_LEVELS.to_vec(), numbers("SPECIAL_LEVELS"));
}
