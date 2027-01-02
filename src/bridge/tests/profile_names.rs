// The profile that a lookup names after its player. The profiles are written by hand.
use serde_json::{Value, json};

use super::bestiary::families;
use super::collections::collections;
use super::fun::steve_types;
use super::help_cards::card_for;
use super::help_words::answer_in_game;
use super::lookups::answers;
use super::profiles::{body, left, profile, selected};
use super::skyblock_lookups::{MOJANG_POLARBLUNK, game_answer, game_answer_about};
use super::*;

fn with_skills(mut profile: Value, mining: u64) -> Value {
    profile["members"][POLARBLUNK.as_str()]["player_data"]["experience"] =
        json!({ "SKILL_MINING": mining });
    profile
}

// Apple is selected, and Pear has the highest level.
fn apple_pear_and_lime() -> String {
    body(&[
        with_skills(profile("Lime", 12), 50),
        with_skills(selected(profile("Apple", 312)), 175),
        with_skills(profile("Pear", 400), 375),
    ])
}

fn answer(command: &str) -> String {
    game_answer(command, &apple_pear_and_lime())
}

const PEAR: &str =
    "SkyBlock level for PolarBlunk (Pear): 400 | Total XP: 40,099 | XP for level 401: 1";
const APPLE: &str =
    "SkyBlock level for PolarBlunk (Apple): 312 | Total XP: 31,299 | XP for level 313: 1";

#[test]
fn a_profile_name_after_the_player_picks_the_profile() {
    let mining = |profile: &str, level: u64, total: u64, next: u64, left: u64| {
        format!(
            "Mining level for PolarBlunk ({profile}): {level} | Total XP: {total} | XP for level {next}: {left}"
        )
    };
    let pear = mining("Pear", 3, 375, 4, 300);
    let average = "PolarBlunk (Pear) skill average 0.3, Farming 0, Mining 3, Combat 0, Foraging 0, Fishing 0, Enchanting 0, Alchemy 0, Carpentry 0, Taming 0, Hunting 0";
    for (command, expected) in [
        ("!level PolarBlunk", APPLE),
        ("!level PolarBlunk pear", PEAR),
        ("!level PolarBlunk PEAR", PEAR),
        ("!level PolarBlunk Pear!!", PEAR),
        ("!level PolarBlunk apple", APPLE),
        ("!level PolarBlunk pear lime", PEAR),
        ("!skills PolarBlunk pear", average),
        ("!skills PolarBlunk mining pear", &pear),
        ("!skills PolarBlunk pear mining", &pear),
        ("!skills PolarBlunk PEAR Mining", &pear),
        (
            "!skills PolarBlunk mining",
            &mining("Apple", 2, 175, 3, 200),
        ),
        // A word that is no skill still ends the arguments, but not the search for the profile.
        ("!skills PolarBlunk farmingg pear mining", average),
        (
            "!skills PolarBlunk mining lime",
            &mining("Lime", 1, 50, 2, 125),
        ),
    ] {
        assert_eq!(answer(command), expected, "{command}");
    }
}

#[test]
fn other_words_after_the_arguments_are_still_ignored() {
    for (command, expected) in [
        ("!level PolarBlunk x7f", APPLE),
        ("!level PolarBlunk ....", APPLE),
        ("!level PolarBlunk pears", APPLE),
        ("!level PolarBlunk pear x7f ....", PEAR),
        ("!level PolarBlunk x7f pear", PEAR),
        ("!level PolarBlunk pear....", PEAR),
    ] {
        assert_eq!(answer(command), expected, "{command}");
    }
}

#[test]
fn the_first_word_is_always_the_player() {
    let mojang = MOJANG_POLARBLUNK.replace("PolarBlunk", "Pear");
    let line = "SkyBlock level for Pear (Apple): 312 | Total XP: 31,299 | XP for level 313: 1";
    let named = |command| game_answer_about("pear", &mojang, command, &apple_pear_and_lime());
    assert_eq!(named("!level pear"), line);
    assert_eq!(
        named("!level pear pear"),
        PEAR.replace("PolarBlunk", "Pear")
    );
}

#[test]
fn a_profile_that_the_player_lacks_gets_the_names_of_the_others() {
    let apple = || selected(profile("Apple", 312));
    for (profiles, expected) in [
        (
            vec![profile("Lime", 12), apple()],
            "PolarBlunk has no profile Pear, only Apple and Lime.",
        ),
        (vec![apple()], "PolarBlunk has no profile Pear, only Apple."),
        (
            vec![left(profile("Pear", 400)), profile("Lime", 12), apple()],
            "PolarBlunk has no profile Pear, only Apple and Lime.",
        ),
        (vec![], "PolarBlunk has no SkyBlock profile."),
    ] {
        let line = game_answer("!level PolarBlunk pear", &body(&profiles));
        assert_eq!(line, expected);
    }
}

// The 21 names of the SkyBlock wiki (hypixelskyblock.minecraft.wiki/w/Profile, read on 2026-12-29).
#[test]
fn each_name_that_hypixel_gives_to_profiles_is_known() {
    for name in [
        "Apple",
        "Banana",
        "Blueberry",
        "Coconut",
        "Cucumber",
        "Grapes",
        "Kiwi",
        "Lemon",
        "Lime",
        "Mango",
        "Orange",
        "Papaya",
        "Peach",
        "Pear",
        "Pineapple",
        "Pomegranate",
        "Raspberry",
        "Strawberry",
        "Tomato",
        "Watermelon",
        "Zucchini",
    ] {
        let profiles = body(&[selected(profile("Other", 312)), profile(name, 12)]);
        let line = game_answer(&format!("!level PolarBlunk {name}"), &profiles);
        assert!(line.contains(&format!("({name}): 12 |")), "{line}");
    }
}

// The line in the game, with an answer to each request of the command.
fn answer_of_any(command: &str) -> String {
    let (mut core, now) = settled_core_with(knows_steve());
    let mut actions = core.handle(steve_types(command), now);
    let mut at = 0;
    while at < actions.len() {
        if let Action::Fetch(fetch) = &actions[at] {
            let fetch = fetch.clone();
            let event = match &fetch {
                Fetch::UuidOfName(_) => fetched(fetch, MOJANG_POLARBLUNK),
                Fetch::Profiles(_) => fetched(fetch, &apple_pear_and_lime()),
                Fetch::Player(_) => fetched(fetch, r#"{"success":true,"player":null}"#),
                Fetch::Election => fetched_with_limit(fetch, 503, "", None),
                Fetch::BestiaryFamilies => families(),
                Fetch::Collections => collections(),
                fetch => panic!("{command}: {fetch:?}"),
            };
            actions.extend(core.handle(event, now));
        }
        at += 1;
    }
    let sent = answers(&mut core, actions, now);
    let [Action::SendInGame(line)] = sent.as_slice() else {
        panic!("{command}: {sent:?}");
    };
    line.clone()
}

#[test]
fn each_profile_lookup_takes_a_profile_name() {
    for command in [
        "level",
        "sb",
        "skills",
        "catacombs",
        "slayer",
        "f7",
        "m3",
        "pb",
        "kuudra",
        "trophyfish",
        "essence",
        "purse",
        "deaths",
        "kills",
        "damage",
        "ap",
        "diana",
        "gifts",
        "fairysouls",
        "chocolate",
        "dragons",
        "rift",
        "shards",
        "traps",
        "scatha",
        "trees",
        "dojo",
        "faction",
        "fishing",
        "minions",
        "jacob",
        "safari",
        "powder",
        "hotm",
        "nucleus",
        "corpses",
        "ores",
        "fossils",
        "hotf",
        "forge",
    ] {
        for (words, expected) in [("", "Apple"), (" pear", "Pear")] {
            let line = answer_of_any(&format!("!{command} PolarBlunk{words}"));
            assert!(line.contains(expected), "{command}{words}: {line}");
        }
    }
}

// Every word after their player is the name of a family or an item, and no family or item of the
// lists has the name of a profile.
#[test]
fn bestiary_and_collection_take_no_profile_name() {
    for (command, expected) in [
        (
            "!bestiary PolarBlunk pear",
            "gc No family or area has that name. Check the spelling.",
        ),
        (
            "!collection PolarBlunk pear",
            "gc No collection has that name. Check the spelling.",
        ),
    ] {
        assert_eq!(answer_of_any(command), expected);
    }
}

#[test]
fn profiles_ignores_a_profile_name() {
    let line = "PolarBlunk has Apple 312 (selected), Pear 400, Lime 12";
    assert_eq!(answer("!profiles PolarBlunk pear"), line);
}

#[test]
fn help_shows_the_profile_as_the_last_argument() {
    for (command, usage) in [
        ("level", "!level [player] [profile]"),
        ("sb", "!sb [player] [profile]"),
        ("skills", "!skills [player] [skill] [profile]"),
        (
            "catacombs",
            "!catacombs [player] [class or floor] [profile]",
        ),
        ("slayer", "!slayer [player] [slayer] [profile]"),
        ("f7", "!f1 to !f7, !m1 to !m7 [player] [profile]"),
        ("pb", "!pb [player] [floor] [profile]"),
        ("kuudra", "!kuudra [player] [profile]"),
        ("lastrun", "!lastrun [player] [profile]"),
        ("trophyfish", "!trophyfish [player] [profile]"),
        ("essence", "!essence [player] [profile]"),
        ("purse", "!purse [player] [profile]"),
        ("networth", "!networth [player] [profile]"),
        ("museum", "!museum [player] [profile]"),
        ("deaths", "!deaths [player] [profile]"),
        ("kills", "!kills [player] [profile]"),
        ("damage", "!damage [player] [profile]"),
        ("ap", "!ap [player] [profile]"),
        ("diana", "!diana [player] [profile]"),
        ("gifts", "!gifts [player] [profile]"),
        ("fairysouls", "!fairysouls [player] [profile]"),
        ("chocolate", "!chocolate [player] [profile]"),
        ("dragons", "!dragons [player] [profile]"),
        ("rift", "!rift [player] [profile]"),
        ("shards", "!shards [player] [profile]"),
        ("traps", "!traps [player] [profile]"),
        ("scatha", "!scatha [player] [profile]"),
        ("trees", "!trees [player] [profile]"),
        ("pet", "!pet [player] [pet] [profile]"),
        ("dojo", "!dojo [player] [profile]"),
        ("faction", "!faction [player] [profile]"),
        ("fishing", "!fishing [player] [profile]"),
        ("minions", "!minions [player] [profile]"),
        ("garden", "!garden [player] [crop] [profile]"),
        ("jacob", "!jacob [player] [profile]"),
        ("safari", "!safari [player] [profile]"),
        ("powder", "!powder [player] [type] [profile]"),
        ("hotm", "!hotm [player] [profile]"),
        ("nucleus", "!nucleus [player] [profile]"),
        ("corpses", "!corpses [player] [profile]"),
        ("ores", "!ores [player] [profile]"),
        ("fossils", "!fossils [player] [profile]"),
        ("hotf", "!hotf [player] [profile]"),
        ("forge", "!forge [player] [profile]"),
        ("profiles", "!profiles [player]"),
        ("bestiary", "!bestiary [player] [family]"),
        ("collection", "!collection <player> <item>"),
        ("coleweight", "!coleweight [player]"),
        ("gexp", "!gexp [player]"),
        ("seen", "!seen <player>"),
    ] {
        let settings = settings().with_coleweight(true);
        let line = answer_in_game(settings.clone(), &format!("!help {command}"));
        assert!(line.starts_with(&format!("{usage}. ")), "{line}");
        let card = card_text(&card_for(settings, command));
        let row = "\n`profile` · A profile, such as Apple";
        assert_eq!(card.contains(row), usage.ends_with("[profile]"), "{card}");
    }
}
