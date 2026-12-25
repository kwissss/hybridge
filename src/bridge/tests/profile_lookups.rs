use super::fun::steve_types;
use super::lookup_overviews::card_facts;
use super::skyblock_lookups::{
    HYPIXEL_EMPTY_PROFILE, HYPIXEL_MEMBER_PROFILES, MOJANG_POLARBLUNK, apple_with, game_answer,
    game_answer_about, matches,
};
use super::*;

// The pattern from formats_default.json of shrimple-guild/pridge at commit 480d447.
const PRIDGE_TROPHY_FISH: &str = r"^Trophy fish for (.+) \((.+)\): Total: (\d+) \| Bronze: (\d+)\/18 \| Silver: (\d+)\/18 \| Gold: (\d+)\/18 \| Diamond: (\d+)\/18$";

// The line in the game and the facts on the card of a lookup of PolarBlunk.
fn assert_lookup(command: &str, profiles: &str, line: &str, facts: &[(&str, &str)]) {
    assert_eq!(
        game_answer(&format!("!{command} PolarBlunk"), profiles),
        line
    );
    assert_eq!(card_facts(command, profiles), facts_section(facts));
}

#[test]
fn bestiary_shows_the_last_claimed_milestone() {
    let line = "Bestiary milestone for PolarBlunk (Apple) is 371, counting claimed rewards.";
    assert_lookup(
        "bestiary",
        HYPIXEL_MEMBER_PROFILES,
        line,
        &[
            ("Bestiary Milestone", "371, counting claimed rewards"),
            ("Profile", "Apple"),
        ],
    );
    assert!(!line.contains(": "));
    assert_eq!(game_answer("!be PolarBlunk", HYPIXEL_MEMBER_PROFILES), line);
}

#[test]
fn bestiary_says_that_a_player_claimed_no_milestone() {
    assert_lookup(
        "bestiary",
        HYPIXEL_EMPTY_PROFILE,
        "PolarBlunk (Cucumber) has claimed no bestiary milestone.",
        &[
            ("Bestiary Milestone", "None claimed"),
            ("Profile", "Cucumber"),
        ],
    );
}

#[test]
fn kuudra_shows_the_runs_of_each_tier() {
    let line = "Kuudra runs for PolarBlunk (Apple) are Basic 34, Hot 133, Burning 2, Fiery 50 \
                and Infernal 420.";
    assert_lookup(
        "kuudra",
        HYPIXEL_MEMBER_PROFILES,
        line,
        &[
            ("Basic", "34"),
            ("Hot", "133"),
            ("Burning", "2"),
            ("Fiery", "50"),
            ("Infernal", "420"),
            ("Profile", "Apple"),
        ],
    );
    assert!(!line.contains(": "));
}

#[test]
fn kuudra_shows_zeros_for_a_player_who_never_fought_it() {
    assert_lookup(
        "kuudra",
        HYPIXEL_EMPTY_PROFILE,
        "Kuudra runs for PolarBlunk (Cucumber) are Basic 0, Hot 0, Burning 0, Fiery 0 and Infernal 0.",
        &[
            ("Basic", "0"),
            ("Hot", "0"),
            ("Burning", "0"),
            ("Fiery", "0"),
            ("Infernal", "0"),
            ("Profile", "Cucumber"),
        ],
    );
}

#[test]
fn trophy_fish_take_the_shape_of_the_pridge_rule() {
    let line = "Trophy fish for PolarBlunk (Apple): Total: 23515 | Bronze: 18/18 | Silver: 18/18 \
                | Gold: 18/18 | Diamond: 17/18";
    assert_lookup(
        "trophyfish",
        HYPIXEL_MEMBER_PROFILES,
        line,
        &[
            ("Total", "23,515"),
            ("Bronze", "18 of 18"),
            ("Silver", "18 of 18"),
            ("Gold", "18 of 18"),
            ("Diamond", "17 of 18"),
            ("Profile", "Apple"),
        ],
    );
    assert_eq!(game_answer("!tf PolarBlunk", HYPIXEL_MEMBER_PROFILES), line);
    let none = "Trophy fish for PolarBlunk (Cucumber): Total: 0 | Bronze: 0/18 | Silver: 0/18 \
                | Gold: 0/18 | Diamond: 0/18";
    assert_eq!(
        game_answer("!trophyfish PolarBlunk", HYPIXEL_EMPTY_PROFILE),
        none
    );
    for line in [line, none] {
        assert!(matches(PRIDGE_TROPHY_FISH, line), "{line}");
    }
}

#[test]
fn essence_shows_each_type_from_most_to_least() {
    let line = "Essence for PolarBlunk (Apple) is Undead 106,525, Crimson 75,214, Wither 31,749, \
                Safari 20,391, Ice 9,891, Diamond 8,396, Gold 6,036, Spider 110 and Dragon 10.";
    assert_lookup(
        "essence",
        HYPIXEL_MEMBER_PROFILES,
        line,
        &[
            ("Undead", "106,525"),
            ("Crimson", "75,214"),
            ("Wither", "31,749"),
            ("Safari", "20,391"),
            ("Ice", "9,891"),
            ("Diamond", "8,396"),
            ("Gold", "6,036"),
            ("Spider", "110"),
            ("Dragon", "10"),
            ("Profile", "Apple"),
        ],
    );
    assert!(!line.contains(": "));
}

#[test]
fn essence_takes_new_types_and_leaves_out_types_with_none() {
    let essence = |types: serde_json::Value| {
        let profiles = apple_with(|member| member["currencies"]["essence"] = types);
        game_answer("!essence PolarBlunk", &profiles)
    };
    assert_eq!(
        essence(serde_json::json!({
            "DEEP_SEA": {"current": 1200.0},
            "WITHER": {"current": 0},
            "ICE": {},
            "GOLD": {"current": 7},
        })),
        "Essence for PolarBlunk (Apple) is Deep sea 1,200 and Gold 7."
    );
    assert_eq!(
        essence(serde_json::json!({"WITHER": {"current": 0}})),
        "PolarBlunk (Apple) has no essence."
    );
}

// The labels come from Hypixel.
#[test]
fn the_name_of_an_essence_changes_neither_the_card_nor_the_shape_of_the_line() {
    let profiles = apple_with(|member| {
        member["currencies"]["essence"] = serde_json::json!({
            "*DEEP*: SEA": {"current": 1200.0},
            "GOLD": {"current": 7},
        });
    });
    assert_lookup(
        "essence",
        &profiles,
        "Essence for PolarBlunk (Apple) is *deep* - sea 1,200 and Gold 7.",
        &[
            (r"\*deep\*: sea", "1,200"),
            ("Gold", "7"),
            ("Profile", "Apple"),
        ],
    );
}

// Each recorded member profile without the inventory also had no essence.
#[test]
fn hidden_essence_gets_a_reply_that_says_how_to_show_it() {
    let without = |inventory: serde_json::Value| {
        let profiles = apple_with(|member| {
            member["currencies"]
                .as_object_mut()
                .unwrap()
                .remove("essence");
            member["inventory"] = inventory;
        });
        game_answer("!essence PolarBlunk", &profiles)
    };
    assert_eq!(
        without(serde_json::json!({"bag_contents": {"sacks_bag": {}}})),
        "PolarBlunk turned off the Inventory API on Apple. Turn it on in the SkyBlock Menu under \
         Settings, API Settings, then try again."
    );
    assert_eq!(
        without(serde_json::json!({"inv_contents": {}})),
        "PolarBlunk (Apple) has no essence."
    );
}

// PolarBlunk's Apple profile, which the changes give this purse, this bank, and this personal
// bank. None leaves a field out.
fn coins(purse: Option<f64>, bank: Option<f64>, personal: Option<f64>) -> String {
    let profiles = apple_with(|member| {
        let member = member.as_object_mut().unwrap();
        member.insert("currencies".into(), purse_of(purse));
        member["profile"]["bank_account"] = personal.into();
    });
    let mut body: serde_json::Value = serde_json::from_str(&profiles).unwrap();
    body["profiles"][1]["banking"] = bank.map_or(
        serde_json::Value::Null,
        |balance| serde_json::json!({"balance": balance}),
    );
    body.to_string()
}

fn purse_of(purse: Option<f64>) -> serde_json::Value {
    purse.map_or(
        serde_json::json!({}),
        |coins| serde_json::json!({"coin_purse": coins}),
    )
}

#[test]
fn purse_shows_the_purse_the_bank_and_the_personal_bank() {
    let line = "PolarBlunk (Apple) has 3.9B coins in the purse, 1B in the bank and 1.1B in the \
                personal bank.";
    assert_lookup(
        "purse",
        HYPIXEL_MEMBER_PROFILES,
        line,
        &[
            ("Purse", "3,932,805,561"),
            ("Bank", "1,000,112,406"),
            ("Personal Bank", "1,052,908,284"),
            ("Profile", "Apple"),
        ],
    );
    assert_eq!(
        game_answer("!bank PolarBlunk", HYPIXEL_MEMBER_PROFILES),
        line
    );
}

#[test]
fn purse_tells_an_empty_bank_from_a_hidden_one() {
    let (purse, bank) = (Some(12_400_000.5), Some(850_000_000.0));
    let cases = [
        (
            "a solo profile",
            coins(purse, bank, None),
            "PolarBlunk (Apple) has 12.4M coins in the purse and 850M in the bank.",
            vec![("Purse", "12,400,000"), ("Bank", "850,000,000")],
        ),
        (
            "a personal bank with less than a coin",
            coins(purse, bank, Some(0.625)),
            "PolarBlunk (Apple) has 12.4M coins in the purse and 850M in the bank.",
            vec![("Purse", "12,400,000"), ("Bank", "850,000,000")],
        ),
        (
            "an empty bank",
            coins(Some(1.0), Some(0.0), Some(0.0)),
            "PolarBlunk (Apple) has 1 coin in the purse and 0 in the bank.",
            vec![("Purse", "1"), ("Bank", "0")],
        ),
        (
            "a hidden bank",
            coins(purse, None, None),
            "PolarBlunk (Apple) has 12.4M coins in the purse, and the bank is hidden.",
            vec![("Purse", "12,400,000"), ("Bank", "Hidden")],
        ),
        (
            "a hidden bank and a personal bank",
            coins(purse, None, Some(50_000_000.0)),
            "PolarBlunk (Apple) has 12.4M coins in the purse and 50M in the personal bank, and \
             the bank is hidden.",
            vec![
                ("Purse", "12,400,000"),
                ("Bank", "Hidden"),
                ("Personal Bank", "50,000,000"),
            ],
        ),
        (
            "no purse",
            coins(None, bank, None),
            "PolarBlunk (Apple) has 850M coins in the bank, and the purse is unknown.",
            vec![("Purse", "Unknown"), ("Bank", "850,000,000")],
        ),
    ];
    for (name, profiles, line, mut facts) in cases {
        facts.push(("Profile", "Apple"));
        assert_eq!(game_answer("!purse PolarBlunk", &profiles), line, "{name}");
        assert_eq!(
            card_facts("purse", &profiles),
            facts_section(&facts),
            "{name}"
        );
        assert!(!line.contains(": "), "{name}");
    }
}

// Some old profiles in Hypixel's answers have no coins at all.
#[test]
fn purse_says_that_a_profile_shows_no_coins() {
    assert_eq!(
        game_answer("!purse PolarBlunk", HYPIXEL_EMPTY_PROFILE),
        "The Hypixel API shows no coins for PolarBlunk (Cucumber). If the Banking API is off, turn \
         it on in the SkyBlock Menu under Settings, API Settings, then try again."
    );
}

#[test]
fn each_line_fits_in_the_game_with_the_longest_name_and_high_numbers() {
    let profiles = apple_with(|member| {
        member["bestiary"]["milestone"]["last_claimed_milestone"] = 1_234.into();
        for tier in ["none", "hot", "burning", "fiery", "infernal"] {
            member["nether_island_player_data"]["kuudra_completed_tiers"][tier] = 1_234_567.into();
        }
        member["trophy_fish"]["blobfish_bronze"] = 123_456_789.into();
        let essence = member["currencies"]["essence"].as_object_mut().unwrap();
        for (_, kind) in essence {
            kind["current"] = 9_999_999.into();
        }
    })
    .replace("Apple", "Pomegranate");
    let mojang = MOJANG_POLARBLUNK.replace("PolarBlunk", "WWWWWWWWWWWWWWWW");
    let cases = [
        (
            "!bestiary",
            "Bestiary milestone for WWWWWWWWWWWWWWWW (Pomegranate) is 1,234, counting claimed \
             rewards.",
        ),
        (
            "!kuudra",
            "Kuudra runs for WWWWWWWWWWWWWWWW (Pomegranate) are Basic 1,234,567, Hot 1,234,567, \
             Burning 1,234,567, Fiery 1,234,567 and Infernal 1,234,567.",
        ),
        (
            "!trophyfish",
            "Trophy fish for WWWWWWWWWWWWWWWW (Pomegranate): Total: 123472734 | Bronze: 18/18 | \
             Silver: 18/18 | Gold: 18/18 | Diamond: 17/18",
        ),
        (
            "!essence",
            "Essence for WWWWWWWWWWWWWWWW (Pomegranate) is Wither 9,999,999, Diamond 9,999,999, \
             Undead 9,999,999, Dragon 9,999,999, Spider 9,999,999, Gold 9,999,999, Ice 9,999,999, \
             Crimson 9,999,999 and Safari 9,999,999.",
        ),
        (
            "!purse",
            "WWWWWWWWWWWWWWWW (Pomegranate) has 3.9B coins in the purse, 1B in the bank and 1.1B \
             in the personal bank.",
        ),
    ];
    for (command, expected) in cases {
        let command = format!("{command} WWWWWWWWWWWWWWWW");
        let answer = game_answer_about("wwwwwwwwwwwwwwww", &mojang, &command, &profiles);
        assert_eq!(answer, expected);
        assert!("gc ".len() + answer.len() <= 256, "{answer}");
    }
}

#[test]
fn two_lookups_of_a_player_within_the_hour_send_one_request() {
    let (mut core, now) = ready_core_with(knows_steve());
    let mut actions = core.handle(steve_types("!purse PolarBlunk"), now);
    let name = Fetch::UuidOfName("polarblunk".into());
    actions.extend(core.handle(fetched(name, MOJANG_POLARBLUNK), now));
    let profiles = Fetch::Profiles(POLARBLUNK);
    let body = HYPIXEL_MEMBER_PROFILES;
    actions.extend(core.handle(fetched(profiles.clone(), body), now));
    let later = now + Duration::from_secs(59 * 60);
    let second = core.handle(steve_types("!f7 PolarBlunk"), later);
    let requests =
        (actions.iter().chain(&second)).filter(|a| **a == Action::Fetch(profiles.clone()));
    assert_eq!(requests.count(), 1);
    let answers = sends_over_time(&mut core, second, later);
    let [Action::SendInGame(answer)] = answers.as_slice() else {
        panic!("{answers:?}");
    };
    assert!(answer.starts_with("gc F7 data for PolarBlunk"), "{answer}");
}
