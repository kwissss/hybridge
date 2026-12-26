// The item names and the price tables come in answers of up to 5 MB, so the core gets a small
// table instead: the ID and the name of each item, the ID, both prices, and the trade of each
// bazaar product, or the ID and the lowest BIN of each item. The coleweight leaderboard of 5,000
// players comes down to the weight of each place. An answer without a table counts as a failed
// read.
use serde_json::{Value, json};

use crate::bridge::{BazaarRow, Fetch, LowestBinRow, NameRow};
use crate::telemetry::NOT_THE_JSON;

// The rows of the small table in an answer, or None without a table.
type Rows = fn(&Value) -> Option<Value>;

// None for a fetch whose whole answer goes to the core.
pub(super) fn rows_of(fetch: &Fetch) -> Option<Rows> {
    let rows: Rows = match fetch {
        Fetch::ItemNames => |answer| item_names(answer).map(|rows| json!(rows)),
        Fetch::Bazaar => |answer| bazaar(answer).map(|rows| json!(rows)),
        Fetch::LowestBins => |answer| lowest_bins(answer).map(|rows| json!(rows)),
        Fetch::ColeweightLeaderboard => |answer| weights(answer).map(|rows| json!(rows)),
        Fetch::UuidOfName(_)
        | Fetch::UuidsOfNames(_)
        | Fetch::NameOfUuid(_)
        | Fetch::Profiles(_)
        | Fetch::Player(_)
        | Fetch::KeyCheck
        | Fetch::Guild(_)
        | Fetch::HypixelStatus
        | Fetch::HypixelMaintenance
        | Fetch::SkyBlockVersion
        | Fetch::Election
        | Fetch::Soopy { .. }
        | Fetch::Coleweight(_)
        | Fetch::ColeweightCosts => return None,
    };
    Some(rows)
}

pub fn table(fetch: &Fetch, body: &str) -> Result<String, &'static str> {
    let answer: Value = serde_json::from_str(body).map_err(|_| NOT_THE_JSON)?;
    match rows_of(fetch).and_then(|rows| rows(&answer)) {
        Some(rows) if rows != json!([]) => Ok(rows.to_string()),
        _ => Err(NOT_THE_JSON),
    }
}

fn successful(answer: &Value) -> Option<&Value> {
    (answer["success"] == true).then_some(answer)
}

fn item_names(answer: &Value) -> Option<Vec<NameRow>> {
    let items = successful(answer)?["items"].as_array()?.iter();
    let rows =
        items.filter_map(|item| Some((item["id"].as_str()?.into(), item["name"].as_str()?.into())));
    Some(rows.collect())
}

// `buy_summary` holds the orders that an instant buy takes, with the best one first. The averages
// in `quick_status` are not the price that a player pays.
fn bazaar(answer: &Value) -> Option<Vec<BazaarRow>> {
    let products = successful(answer)?["products"].as_object()?.iter();
    let rows = products.map(|(id, product)| {
        let first = |orders: &str| product[orders][0]["pricePerUnit"].as_f64();
        let traded = |week: &str| product["quick_status"][week].as_u64().unwrap_or(0);
        let trade = traded("buyMovingWeek").saturating_add(traded("sellMovingWeek"));
        (
            id.clone(),
            first("buy_summary"),
            first("sell_summary"),
            trade,
        )
    });
    Some(rows.collect())
}

fn lowest_bins(answer: &Value) -> Option<Vec<LowestBinRow>> {
    let prices = answer.as_object()?.iter();
    let rows = prices.filter_map(|(id, price)| Some((id.clone(), price.as_f64()?)));
    Some(rows.collect())
}

// The weight of each place, from the first one on. A missing row would move the places after it.
fn weights(answer: &Value) -> Option<Vec<f64>> {
    let rows = answer.as_array()?.iter().zip(1_u64..);
    rows.map(|(row, place)| {
        let weight = row["coleweight"].as_str()?.parse().ok()?;
        (row["rank"] == place).then_some(weight)
    })
    .collect()
}
