// How the coins of !purse and !networth changed in 7 days. They go up and down, unlike the counts of
// the other stat commands.
use serde_json::{Value, json};

use super::gains::{DAY, World, answer_with, profile};
use super::networth::{museums, profile_id};
use super::*;

// The purse, the bank, and the personal bank. None for a field that Hypixel leaves out.
type Coins = [Option<u64>; 3];

const COINS: Coins = [Some(3_900_000_000), Some(1_000_000_000), Some(50_000_000)];
const TOTAL: f64 = 12_400_000_000.0;

fn holds([purse, bank, personal]: Coins) -> Value {
    let mut profile = profile(&json!({
        "currencies": {"coin_purse": purse},
        "profile": {"bank_account": personal},
        "inventory": {"inv_contents": {"type": 0, "data": "H4sI"}},
    }));
    profile["banking"] = json!({"balance": bank});
    profile
}

// The museum is hidden without its body.
fn answers(now: &Value, museum: Option<Value>) -> impl Fn(Fetch) -> Event + use<> {
    let profiles = answer_with(std::slice::from_ref(now));
    move |fetch| {
        let body = match &fetch {
            Fetch::Profiles(_) => profiles.clone(),
            Fetch::Museum(profile) => {
                assert_eq!(*profile, profile_id());
                let members = museum
                    .clone()
                    .map_or_else(|| json!({}), |museum| json!({POLARBLUNK.as_str(): museum}));
                museums(members).to_string()
            }
            Fetch::NetworthPrices | Fetch::NetworthItems => String::new(),
            fetch => panic!("{fetch:?}"),
        };
        fetched(fetch, &body)
    }
}

fn donations() -> Value {
    json!({"value": 1, "items": {}, "special": []})
}

#[test]
fn the_coins_show_how_they_changed() {
    let [purse, bank, personal] = COINS;
    for (label, before, now, of_purse, of_networth) in [
        (
            "no change",
            COINS,
            COINS,
            "purse **3.9B** coins, bank **1B**, personal bank **50M**",
            "purse 3.9B, bank 1B, personal bank 50M",
        ),
        (
            "a purse that fell, and banks that rose",
            [Some(4_020_000_000), Some(950_000_000), Some(49_999_650)],
            COINS,
            "purse **3.9B** (-120M) coins, bank **1B** (+50M), personal bank **50M** (+350)",
            "purse 3.9B (-120M), bank 1B (+50M), personal bank 50M (+350)",
        ),
        (
            "a purse that rose, and banks that fell",
            [Some(2_700_000_000), Some(1_000_000_001), Some(50_012_000)],
            COINS,
            "purse **3.9B** (+1.2B) coins, bank **1B** (-1), personal bank **50M** (-12K)",
            "purse 3.9B (+1.2B), bank 1B (-1), personal bank 50M (-12K)",
        ),
        (
            "all spent",
            [purse, bank, Some(0)],
            [Some(0), Some(0), Some(0)],
            "purse **0** (-3.9B) coins, bank **0** (-1B)",
            "purse 0 (-3.9B), bank 0 (-1B)",
        ),
        (
            "nothing before",
            [Some(0), Some(0), Some(0)],
            COINS,
            "purse **3.9B** (+3.9B) coins, bank **1B** (+1B), personal bank **50M** (+50M)",
            "purse 3.9B (+3.9B), bank 1B (+1B), personal bank 50M (+50M)",
        ),
        (
            "coins that were hidden",
            [Some(3_800_000_000), None, None],
            COINS,
            "purse **3.9B** (+100M) coins, bank **1B**, personal bank **50M**",
            "purse 3.9B (+100M), bank 1B, personal bank 50M",
        ),
        (
            "coins that are hidden now",
            [Some(3_800_000_000), bank, personal],
            [purse, None, None],
            "purse **3.9B** (+100M) coins, bank hidden",
            "purse 3.9B (+100M), bank hidden",
        ),
        (
            "a purse that was unknown",
            [None, bank, personal],
            COINS,
            "purse **3.9B** coins, bank **1B**, personal bank **50M**",
            "purse 3.9B, bank 1B, personal bank 50M",
        ),
        (
            "a purse that is unknown now",
            [purse, Some(900_000_000), personal],
            [None, bank, personal],
            "purse unknown, bank **1B** (+100M) coins, personal bank **50M**",
            "purse unknown, bank 1B (+100M), personal bank 50M",
        ),
    ] {
        let of_networth = format!("networth **12.4B**, {of_networth}");
        for (command, expected) in [("!purse", of_purse), ("!networth", &of_networth)] {
            let mut world = World::new();
            world.networth = TOTAL;
            world.read_before(DAY, &[holds(before)]);
            let answers = answers(&holds(now), Some(donations()));
            let shown = world.asks(0, &format!("{command} PolarBlunk"), &answers);
            let expected = format!("**PolarBlunk** (Apple) {expected}");
            assert_eq!(shown.post, expected, "{label}");
            assert_eq!(shown.line, expected.replace("**", ""), "{label}");
        }
    }
}

#[test]
fn a_networth_changes_from_the_oldest_total_of_7_days_that_counts_the_same() {
    const BOTH: [bool; 2] = [true, true];
    const NO_BANK: [bool; 2] = [false, true];
    const NO_MUSEUM: [bool; 2] = [true, false];
    const NEITHER: [bool; 2] = [false, false];
    for (label, counted, before, expected) in [
        ("no total before", BOTH, vec![], ""),
        (
            "rose",
            BOTH,
            vec![(DAY, 12_090_000_000.0, BOTH)],
            " (+310M)",
        ),
        (
            "fell",
            BOTH,
            vec![(DAY, 13_600_000_000.0, BOTH)],
            " (-1.2B)",
        ),
        ("less than a coin", BOTH, vec![(DAY, TOTAL + 0.4, BOTH)], ""),
        ("a coin", BOTH, vec![(DAY, TOTAL - 0.6, BOTH)], " (+1)"),
        (
            "the oldest of three",
            BOTH,
            vec![
                (3 * DAY, TOTAL - 3.0, BOTH),
                (5 * DAY, TOTAL - 5.0, BOTH),
                (DAY, TOTAL - 1.0, BOTH),
            ],
            " (+5)",
        ),
        (
            "7 days",
            BOTH,
            vec![
                (7 * DAY + 1, TOTAL - 9.0, BOTH),
                (7 * DAY, TOTAL - 7.0, BOTH),
            ],
            " (+7)",
        ),
        (
            "only the bank before",
            BOTH,
            vec![(DAY, 1.0, NO_MUSEUM)],
            "",
        ),
        (
            "only the museum before",
            BOTH,
            vec![(DAY, 1.0, NO_BANK)],
            "",
        ),
        ("the bank only before", NO_BANK, vec![(DAY, 1.0, BOTH)], ""),
        (
            "the museum only before",
            NO_MUSEUM,
            vec![(DAY, 1.0, BOTH)],
            "",
        ),
        (
            "both hidden then and now",
            NEITHER,
            vec![(2 * DAY, 1.0, BOTH), (DAY, TOTAL - 2.0, NEITHER)],
            " (+2)",
        ),
    ] {
        let mut world = World::new();
        world.networth = TOTAL;
        for (seconds, total, counted) in before {
            world.calculated_before(seconds, total, counted);
        }
        let [bank, museum] = counted;
        let coins = [Some(5), bank.then_some(6), None];
        let answers = answers(&holds(coins), museum.then(donations));
        let shown = world.asks(0, "!networth PolarBlunk", &answers);
        let expected = format!(
            "**PolarBlunk** (Apple) networth **12.4B**{expected}, purse 5, bank {}{}",
            if bank { "6" } else { "hidden" },
            if museum { "" } else { ", museum hidden" },
        );
        assert_eq!(shown.post, expected, "{label}");
        assert_eq!(shown.line, expected.replace("**", ""), "{label}");
    }
}

// The longest names, with the longest shortened numbers.
#[test]
fn the_longest_line_with_coins_has_room_for_its_changes() {
    let player = "ExampleMember_01";
    let pomegranate = |coins: u64| {
        let mut profile = holds([Some(coins); 3]);
        profile["cute_name"] = "Pomegranate".into();
        profile
    };
    let many = 123_400_000_000;
    for (command, expected) in [
        (
            "!purse",
            "purse 123.4B (+123.4B) coins, bank 123.4B (+123.4B), personal bank 123.4B (+123.4B)",
        ),
        (
            "!networth",
            "networth 123.4B (+123.4B), purse 123.4B (+123.4B), bank 123.4B (+123.4B), personal bank 123.4B (+123.4B), museum hidden",
        ),
    ] {
        let mut world = World::with(settings(), player);
        world.networth = 123_400_000_000.0;
        world.read_before(DAY, &[pomegranate(0)]);
        world.calculated_before(DAY, 0.0, [true, false]);
        let answers = answers(&pomegranate(many), None);
        let tries = world.tries(&format!("{command} {player}"), &answers);
        assert!(
            tries[1].starts_with(&format!("gc {player} (Pomegranate) {expected} ")),
            "{tries:?}"
        );
    }
}
