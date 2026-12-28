use std::io::Write;
use std::time::Duration;

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use flate2::Compression;
use flate2::write::GzEncoder;
use serde_json::{Value, json};

use super::Networth;
use super::engine::{LIMITS, Limits};
use crate::bridge::{NetworthFailure, NetworthQuestion, NetworthTable};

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

// A byte array of 3 million zeros, in a compound without a name.
fn bomb() -> String {
    let size: i32 = 3_000_000;
    let mut nbt = vec![10, 0, 0, 7, 0, 1, b'a'];
    nbt.extend(size.to_be_bytes());
    nbt.extend(vec![0; size as usize]);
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
        ("too big", bomb()),
    ] {
        assert_eq!(
            coins(&networth, holding(&data)).await,
            Err(NetworthFailure::Undecodable),
            "{label}"
        );
    }
    assert_eq!(coins(&networth, profile()).await, expected("profile"));
}

#[tokio::test]
async fn a_script_that_runs_too_long_is_stopped() {
    let time = Duration::from_millis(1);
    let networth = loaded(Limits { time, ..LIMITS }).await;
    assert_eq!(
        coins(&networth, profile()).await,
        Err(NetworthFailure::Other)
    );
}

#[tokio::test]
async fn a_script_that_needs_too_much_memory_is_stopped() {
    let slots: i32 = 200_000;
    let mut nbt = vec![10, 0, 0, 9, 0, 1, b'i', 10];
    nbt.extend(slots.to_be_bytes());
    nbt.extend(vec![0; slots as usize + 1]);
    let empty_slots = holding(&packed(&nbt));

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
        (NetworthTable::Prices, r#"{ "error": "not found" }"#),
        (NetworthTable::Items, r#"{ "success": false }"#),
        (NetworthTable::Items, r#"{ "success": true, "items": [] }"#),
    ] {
        assert!(networth.load(table, body.into()).await.is_err(), "{body}");
    }
    assert_eq!(coins(&networth, profile()).await, expected("profile"));
}
