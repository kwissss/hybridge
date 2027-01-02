// The item names and the price tables come in answers of up to 5 MB, so the core gets a small
// table instead: the ID and the name of each item, the ID, both prices, and the trade of each
// bazaar product, or the ID and the lowest BIN of each item. The Coleweight leaderboard of 5,000
// players comes down to the weight of each place, the bestiary to the name, the areas, the mob IDs,
// and the tiers of each family, and the collections to the item ID, the name, and the tiers of each
// one. An answer without a table counts as a failed read.
use serde_json::{Value, json};

use crate::bridge::{BazaarRow, CollectionRow, FamilyRow, Fetch, LowestBinRow, NameRow};
use crate::telemetry::NOT_THE_JSON;

type Rows = fn(&Value) -> Option<Value>;

// None for a fetch whose whole answer goes to the core.
pub(super) fn rows_of(fetch: &Fetch) -> Option<Rows> {
    let rows: Rows = match fetch {
        Fetch::ItemNames => |answer| item_names(answer).map(|rows| json!(rows)),
        Fetch::Bazaar => |answer| bazaar(answer).map(|rows| json!(rows)),
        Fetch::LowestBins => |answer| lowest_bins(answer).map(|rows| json!(rows)),
        Fetch::ColeweightLeaderboard => |answer| weights(answer).map(|rows| json!(rows)),
        Fetch::BestiaryFamilies => |answer| bestiary(answer).map(|rows| json!(rows)),
        Fetch::Collections => |answer| collections(answer).map(|rows| json!(rows)),
        Fetch::UuidOfName(_)
        | Fetch::UuidsOfNames(_)
        | Fetch::NameOfUuid(_)
        | Fetch::Profiles(_)
        | Fetch::Player(_)
        | Fetch::OnlineStatus(_)
        | Fetch::KeyCheck
        | Fetch::GuildKeyCheck
        | Fetch::Guild(_)
        | Fetch::GuildOf(_)
        | Fetch::GuildByName(_)
        | Fetch::HypixelStatus
        | Fetch::HypixelMaintenance
        | Fetch::SkyBlockVersion
        | Fetch::PatchNotes
        | Fetch::Election
        | Fetch::FireSales
        | Fetch::BingoEvent
        | Fetch::Museum(_)
        | Fetch::Garden(_)
        | Fetch::Bingo(_)
        | Fetch::NetworthPrices
        | Fetch::NetworthItems
        | Fetch::Coleweight(_)
        | Fetch::ColeweightCosts
        | Fetch::LatestRelease => return None,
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

// Beside the brackets, each entry is a category, which holds its families in `mobs`, or
// subcategories that do.
fn bestiary(answer: &Value) -> Option<Vec<FamilyRow>> {
    let mut rows = Vec::new();
    for category in answer.as_object()?.values() {
        let Some(name) = category["name"].as_str() else {
            continue;
        };
        let subcategories = (category.as_object()?.values())
            .filter_map(|group| Some((group, vec![name, group["name"].as_str()?])));
        for (group, areas) in std::iter::once((category, vec![name])).chain(subcategories) {
            let areas: Vec<String> = areas.into_iter().map(String::from).collect();
            let families = group["mobs"].as_array().into_iter().flatten();
            rows.extend(families.filter_map(|family| {
                Some((
                    family["name"].as_str()?.into(),
                    areas.clone(),
                    strings(&family["mobs"])?,
                    tiers(answer, family)?,
                ))
            }));
        }
    }
    Some(rows)
}

fn strings(list: &Value) -> Option<Vec<String>> {
    (list.as_array()?.iter())
        .map(|text| text.as_str().map(String::from))
        .collect()
}

// The kills that each tier of a family needs: the numbers of its bracket, up to its cap.
fn tiers(answer: &Value, family: &Value) -> Option<Vec<u64>> {
    let brackets = match family["bracketType"].as_str() {
        Some(kind) => &answer["bracketSets"][kind],
        None => &answer["brackets"],
    };
    let bracket = brackets[family["bracket"].as_u64()?.to_string()].as_array()?;
    let cap = family["cap"].as_u64()?;
    let tiers = bracket.iter().filter_map(Value::as_u64);
    Some(tiers.filter(|kills| *kills <= cap).collect())
}

// Each category holds its collections in `items`, by the ID of their item.
fn collections(answer: &Value) -> Option<Vec<CollectionRow>> {
    let categories = successful(answer)?["collections"].as_object()?.values();
    let items = categories.filter_map(|category| category["items"].as_object());
    let rows = items.flatten().filter_map(|(id, item)| {
        let tiers = item["tiers"].as_array()?.iter();
        let tiers: Option<Vec<u64>> = tiers.map(|tier| tier["amountRequired"].as_u64()).collect();
        Some((id.clone(), item["name"].as_str()?.into(), tiers?))
    });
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
