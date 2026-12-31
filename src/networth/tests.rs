use std::cell::Cell;
use std::io::Write;
use std::time::{Duration, Instant};

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use flate2::Compression;
use flate2::write::GzEncoder;
use rquickjs::{Context, Runtime};
use serde_json::{Map, Value, json};
use tokio::task::JoinSet;

use super::Networth;
use super::engine::{LIMITS, Limits};
use super::nbt::{self, Budget};
use crate::bridge::{NetworthFailure, NetworthQuestion, NetworthTable};
use crate::telemetry::NOT_THE_JSON;

macro_rules! fixture {
    ($name:literal) => {
        include_str!(concat!("../bridge/tests/fixtures/networth/", $name))
    };
}

const PRICES: &str = fixture!("prices.json");
const ITEMS: &str = fixture!("items.json");
const PLAYER: &str = "11111111111111111111111111111111";

// A debug build runs the scripts many times slower than a release, also beside other tests.
const PATIENT: Limits = Limits {
    time: Duration::from_secs(60),
    ..LIMITS
};

fn json_of(text: &str) -> Value {
    serde_json::from_str(text).expect("the fixture is JSON")
}

// What the unchanged library gives on Node.js, by scripts/networth-totals.cjs, in whole coins.
fn expected(name: &str) -> Result<f64, NetworthFailure> {
    Ok(recorded(name, "total"))
}

fn recorded(name: &str, number: &str) -> f64 {
    let number = json_of(fixture!("totals.json"))[name][number].as_f64();
    number.expect("the fixture has the number").round()
}

async fn coins(networth: &Networth, question: NetworthQuestion) -> Result<f64, NetworthFailure> {
    (networth.calculate(question).await).map(|networth| networth.total.round())
}

fn case(name: &str) -> NetworthQuestion {
    alone(json_of(fixture!("cases.json"))[name].clone())
}

fn alone(member: Value) -> NetworthQuestion {
    NetworthQuestion {
        member,
        museum: None,
        bank: 0,
    }
}

fn profile() -> NetworthQuestion {
    let profile = &json_of(fixture!("profiles.json"))["profiles"][0];
    NetworthQuestion {
        member: profile["members"][PLAYER].clone(),
        museum: Some(json_of(fixture!("museum.json"))["members"][PLAYER].clone()),
        bank: 956_000_000,
    }
}

async fn loaded(limits: Limits) -> Networth {
    let networth = Networth::with_limits(limits);
    for (table, body) in [
        (NetworthTable::Prices, PRICES),
        (NetworthTable::Items, ITEMS),
    ] {
        assert_eq!(networth.load(table, body.into()).await, Ok(()));
    }
    networth
}

// A player with one inventory, which holds the given data.
fn holding(data: &str) -> NetworthQuestion {
    let inventory = json!({ "inv_contents": { "type": 0, "data": data } });
    alone(json!({ "player_data": {}, "inventory": inventory }))
}

fn packed(nbt: &[u8]) -> String {
    let mut gzip = GzEncoder::new(Vec::new(), Compression::best());
    gzip.write_all(nbt).expect("a Vec takes every byte");
    BASE64_STANDARD.encode(gzip.finish().expect("a Vec takes every byte"))
}

#[tokio::test]
async fn both_numbers_are_the_ones_of_the_library_on_node() {
    let networth = loaded(PATIENT).await;
    let without_museum = NetworthQuestion {
        museum: None,
        ..profile()
    };
    for (name, question) in [
        ("profile", profile()),
        ("profile without museum", without_museum),
        ("cake bag", case("cake bag")),
        ("toolkit", case("toolkit")),
        ("pet item", case("pet item")),
    ] {
        let calculated = networth.calculate(question).await.expect(name);
        assert_eq!(Ok(calculated.total.round()), expected(name), "{name}");
        let without = calculated.without_cosmetics.map(f64::round);
        assert_eq!(without, Some(recorded(name, "withoutCosmetics")), "{name}");
    }
}

// The library ignores a value that it does not expect, so a total can hide a wrong one.
#[test]
fn each_kind_of_nbt_value_reaches_the_script() {
    let long = (1_i64 << 40).to_be_bytes();
    let mut nbt = vec![10, 0, 0];
    for (name, kind, value) in [
        (b'a', 1, vec![255]),
        (b'b', 2, vec![255, 254]),
        (b'c', 3, vec![255, 255, 255, 253]),
        (b'd', 4, long.to_vec()),
        (b'e', 5, 1.5_f32.to_be_bytes().to_vec()),
        (b'f', 6, 2.25_f64.to_be_bytes().to_vec()),
        (b'g', 7, vec![0, 0, 0, 2, 1, 200]),
        (b'h', 8, vec![0, 1, b'x']),
        // A list without a kind.
        (b'i', 9, vec![0, 0, 0, 0, 0]),
        (b'j', 11, vec![0, 0, 0, 2, 0, 0, 0, 7, 255, 255, 255, 249]),
        (b'k', 12, [&[0, 0, 0, 1][..], &long].concat()),
        // 12 lists in one another. The deepest real item has 9 levels.
        (b'l', 9, [[9, 0, 0, 0, 1].repeat(11), vec![0; 5]].concat()),
    ] {
        nbt.extend([kind, 0, 1, name]);
        nbt.extend(value);
    }
    nbt.push(0);
    let data = nbt::bytes_of(&packed(&nbt)).ok().expect("it is base64");
    let budget = Budget {
        ends: Cell::new(Instant::now() + PATIENT.time),
        unpacked: Cell::new(PATIENT.unpacked),
    };
    let context = Context::full(&Runtime::new().unwrap()).unwrap();
    let decoded = context.with(|ctx| {
        let value = nbt::decoded(&ctx, &data, &budget).ok()?;
        ctx.json_stringify(value).ok()??.to_string().ok()
    });
    assert_eq!(
        decoded.expect("it is NBT data"),
        concat!(
            r#"{"a":-1,"b":-2,"c":-3,"d":1099511627776,"e":1.5,"f":2.25,"g":[1,200],"h":"x","#,
            r#""i":[],"j":[7,-7],"k":[1099511627776],"l":[[[[[[[[[[[[]]]]]]]]]]]]}"#
        )
    );
}

// A list named `i` with the given compounds, in a compound without a name.
fn list_of(count: i32, compound: &[u8]) -> String {
    let mut nbt = vec![10, 0, 0, 9, 0, 1, b'i', 10];
    nbt.extend(count.to_be_bytes());
    nbt.extend(compound.repeat(count as usize));
    nbt.push(0);
    packed(&nbt)
}

#[tokio::test]
async fn an_item_that_cannot_be_decoded_fails_only_its_lookup() {
    let networth = loaded(PATIENT).await;
    // Lists that hold one another, far deeper than a real item.
    let deep: Vec<u8> = [10, 0, 0, 9, 0, 1, b'a']
        .into_iter()
        .chain([9, 0, 0, 0, 1].repeat(100_000))
        .collect();
    let mut wrong_checksum = nbt::bytes_of(&list_of(1, &[0])).ok().unwrap();
    let checksum = wrong_checksum.len() - 8;
    wrong_checksum[checksum] ^= 1;
    for (label, data) in [
        ("no base64", "???".to_string()),
        ("a wrong checksum", BASE64_STANDARD.encode(wrong_checksum)),
        ("no gzip", BASE64_STANDARD.encode("text")),
        ("no NBT", packed(b"text")),
        ("nothing in it", packed(b"")),
        (
            "cut short",
            packed(&[10, 0, 0, 9, 0, 1, b'i', 10, 0, 0, 0, 1]),
        ),
        (
            "an impossible length",
            packed(&[10, 0, 0, 7, 0, 1, b'a', 127, 255, 255, 255]),
        ),
        ("too deep", packed(&deep)),
    ] {
        assert_eq!(
            coins(&networth, holding(&data)).await,
            Err(NetworthFailure::Undecodable),
            "{label}"
        );
    }
    assert_eq!(coins(&networth, profile()).await, expected("profile"));
}

// A compound without a name and without its end, which names the same byte again and again. It gives
// the script almost nothing. Each byte takes 5 bytes.
fn same_byte(count: usize) -> Vec<u8> {
    [&[10, 0, 0][..], &[1, 0, 1, b'a', 1].repeat(count)].concat()
}

#[tokio::test]
async fn all_items_of_a_lookup_share_one_limit() {
    let networth = loaded(Limits {
        unpacked: 1 << 20,
        ..PATIENT
    })
    .await;
    let kilobytes = |count: usize| {
        let nbt = [same_byte(count * 200), vec![0]].concat();
        json!({ "type": 0, "data": packed(&nbt) })
    };
    let backpacks = |count: usize, items: Value| {
        let backpacks: Map<String, Value> = (0..count)
            .map(|at| (at.to_string(), items.clone()))
            .collect();
        let inventory = json!({ "backpack_contents": backpacks });
        alone(json!({ "player_data": {}, "inventory": inventory }))
    };
    for (label, question, expected) in [
        ("one", backpacks(1, kilobytes(100)), Ok(0.0)),
        (
            "many",
            backpacks(18, kilobytes(100)),
            Err(NetworthFailure::Other),
        ),
        (
            "a big one",
            backpacks(1, kilobytes(1_100)),
            Err(NetworthFailure::Other),
        ),
    ] {
        assert_eq!(coins(&networth, question).await, expected, "{label}");
    }
    assert_eq!(coins(&networth, profile()).await, expected("profile"));
}

#[tokio::test]
async fn a_lookup_that_runs_too_long_is_stopped() {
    let networth = loaded(Limits {
        time: Duration::from_secs(1),
        memory: 1 << 30,
        unpacked: 1 << 30,
    })
    .await;
    // Items with only an ID, which take the script far longer than their decoding.
    let id = [&[8, 0, 2][..], b"id", &[0, 1, b'X', 0]].concat();
    let item = [
        &[10, 0, 3][..],
        b"tag",
        &[10, 0, 15],
        b"ExtraAttributes",
        &id,
        &[0, 0],
    ]
    .concat();
    // Without a limit on the time of the decoding, the missing end would make it unreadable.
    let long = packed(&same_byte(10_000_000));
    for (label, data) in [("script", list_of(200_000, &item)), ("decoding", long)] {
        assert_eq!(
            coins(&networth, holding(&data)).await,
            Err(NetworthFailure::Other),
            "{label}"
        );
        assert_eq!(
            coins(&networth, profile()).await,
            expected("profile"),
            "{label}"
        );
    }
}

#[tokio::test]
async fn a_script_that_needs_too_much_memory_is_stopped() {
    let empty_slots = holding(&list_of(200_000, &[0]));

    let networth = loaded(PATIENT).await;
    assert_eq!(coins(&networth, empty_slots.clone()).await, Ok(0.0));
    let networth = loaded(Limits {
        memory: 8 << 20,
        ..PATIENT
    })
    .await;
    assert_eq!(
        coins(&networth, empty_slots).await,
        Err(NetworthFailure::Other)
    );
    assert_eq!(coins(&networth, profile()).await, expected("profile"));
}

#[tokio::test]
async fn a_total_needs_both_tables() {
    let networth = Networth::with_limits(PATIENT);
    assert_eq!(
        coins(&networth, profile()).await,
        Err(NetworthFailure::Other)
    );
}

#[tokio::test]
async fn an_answer_that_is_no_table_keeps_the_old_one() {
    let networth = loaded(PATIENT).await;
    for (table, body) in [
        (NetworthTable::Prices, "<html>"),
        (NetworthTable::Prices, "{}"),
        (NetworthTable::Prices, "[]"),
        (NetworthTable::Prices, r#"{ "error": "not found" }"#),
        (NetworthTable::Items, "[]"),
        (NetworthTable::Items, r#""text""#),
        (NetworthTable::Items, "5"),
        (NetworthTable::Items, r#"{ "success": false }"#),
        (NetworthTable::Items, r#"{ "success": true, "items": [] }"#),
    ] {
        let loaded = networth.load(table, body.into()).await;
        assert_eq!(loaded, Err(NOT_THE_JSON), "{body}");
    }
    assert_eq!(coins(&networth, profile()).await, expected("profile"));
}

#[tokio::test]
async fn a_lookup_or_a_table_that_finds_the_queue_full_fails_at_once() {
    let networth = loaded(PATIENT).await;
    let mut lookups = JoinSet::new();
    for _ in 0..40 {
        let networth = networth.clone();
        lookups.spawn(async move { coins(&networth, profile()).await });
    }
    // Each lookup joins the queue or fails. The engine can take one from it meanwhile, which makes
    // room for one table.
    tokio::task::yield_now().await;
    let load = || networth.load(NetworthTable::Prices, PRICES.into());
    let (first, second, third) = tokio::join!(load(), load(), load());
    let full = Err("the queue of the networth engine is full");
    assert!([first, second, third].contains(&full));
    let totals = lookups.join_all().await;
    let (right, full): (Vec<_>, Vec<_>) = totals.into_iter().partition(Result::is_ok);
    assert!(
        right.iter().all(|total| *total == expected("profile")),
        "{right:?}"
    );
    assert!(right.len() >= 8, "{right:?}");
    assert!(
        !full.is_empty()
            && full
                .iter()
                .all(|total| *total == Err(NetworthFailure::Other)),
        "{full:?}"
    );
    assert_eq!(coins(&networth, profile()).await, expected("profile"));
}
