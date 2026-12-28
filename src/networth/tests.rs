use std::io::Write;
use std::time::Duration;

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use flate2::Compression;
use flate2::write::GzEncoder;
use serde_json::{Map, Value, json};
use tokio::task::JoinSet;

use super::Networth;
use super::engine::{LIMITS, Limits};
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
    let total = json_of(fixture!("totals.json"))[name].as_f64();
    Ok(total.expect("the fixture has the total").round())
}

async fn coins(networth: &Networth, question: NetworthQuestion) -> Result<f64, NetworthFailure> {
    networth.total(question).await.map(f64::round)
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
async fn a_total_is_the_one_of_the_library_on_node() {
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
        assert_eq!(coins(&networth, question).await, expected(name), "{name}");
    }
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
    for (label, data) in [
        ("no base64", "???".to_string()),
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
async fn a_lookup_that_finds_the_queue_full_fails_at_once() {
    let networth = loaded(PATIENT).await;
    let mut lookups = JoinSet::new();
    for _ in 0..40 {
        let networth = networth.clone();
        lookups.spawn(async move { coins(&networth, profile()).await });
    }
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
