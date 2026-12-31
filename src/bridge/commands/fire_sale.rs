use std::collections::HashMap;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::Value;

use super::{Category, Definition, Invocation, Level, Run};
use crate::bridge::answer_style::{duration, noun, thousands};
use crate::bridge::bold::{bold, on_discord, without_bold};
use crate::bridge::cached::Cached;
use crate::bridge::cards::unix;
use crate::bridge::fetches::{Fetch, unavailable};
use crate::bridge::in_game::GameLine;
use crate::bridge::{Action, CommandAnswer, Core, Requester, item_names};

pub const FIRE_SALE: Definition = Definition {
    aliases: &["firesales", "fs"],
    category: Some(Category::SkyBlock),
    ..Definition::new(
        "firesale",
        "Fire Sale",
        "Show the current Fire Sale, or the next one",
        Level::Everyone,
        Duration::from_secs(10),
        Run::Chat(fire_sale),
    )
};

// An answer of Hypixel counts for this long.
const FRESH: Duration = Duration::from_secs(300);

pub(in crate::bridge) struct FireSales {
    // The members who wait for the read in flight, which answers them all.
    asked: Vec<Requester>,
    sales: Cached<Vec<Sale>>,
}

impl Default for FireSales {
    fn default() -> Self {
        Self {
            asked: Vec::new(),
            sales: Cached::fresh_only(FRESH),
        }
    }
}

// One item, which Hypixel sells in a limited number.
struct Sale {
    id: String,
    // The name that the words of the ID give.
    id_name: String,
    start: SystemTime,
    end: SystemTime,
    // The full stock. Hypixel does not say whether the number goes down during a sale.
    amount: u64,
    gems: u64,
}

impl Sale {
    fn read(json: &Value) -> Option<Self> {
        let time = |key: &str| Some(UNIX_EPOCH + Duration::from_millis(json[key].as_u64()?));
        let id = json["item_id"].as_str()?;
        Some(Self {
            id: id.into(),
            id_name: item_names::from_id(id)?,
            start: time("start")?,
            end: time("end")?,
            amount: json["amount"].as_u64()?,
            gems: json["price"].as_u64()?,
        })
    }

    fn text(&self, names: Option<&HashMap<String, String>>) -> String {
        let name = names.and_then(|names| names.get(&self.id));
        format!(
            "{} {} for {} {}",
            name.unwrap_or(&self.id_name),
            thousands(self.amount),
            bold(thousands(self.gems)),
            noun(self.gems, "gem", "gems")
        )
    }
}

// None for an answer without a list, or when it lists sales and none of them is readable.
fn read(body: &str) -> Option<Vec<Sale>> {
    let json: Value = serde_json::from_str(body).ok()?;
    let listed = json["sales"].as_array()?;
    let sales: Vec<Sale> = listed.iter().filter_map(Sale::read).collect();
    (listed.is_empty() || !sales.is_empty()).then_some(sales)
}

fn fire_sale(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    if !core.fire_sales.sales.state(now).is_missing() {
        return core.fire_sale_answer(invocation.requester, now);
    }
    let (wait, requester) = invocation.requester.waits(false);
    core.fire_sales.asked.push(requester);
    let mut actions: Vec<Action> = wait.into_iter().collect();
    actions.extend(core.fetch(Fetch::FireSales, now));
    actions
}

impl Core {
    pub(in crate::bridge) fn fire_sales_fetched(
        &mut self,
        body: Option<&str>,
        now: Instant,
    ) -> Vec<Action> {
        let sales = body.and_then(read);
        let wall = self.wall_time(now);
        let needs_names = (sales.iter().flatten()).any(|sale| sale.end > wall)
            && self.item_list.state(now).is_missing();
        self.fire_sales.sales.store(sales, now);
        let mut actions: Vec<Action> = std::mem::take(&mut self.fire_sales.asked)
            .into_iter()
            .flat_map(|requester| self.fire_sale_answer(requester, now))
            .collect();
        // The list has several MB, so it only helps the next answer.
        if needs_names {
            actions.extend(self.fetch(Fetch::ItemNames, now));
        }
        actions
    }

    fn fire_sale_answer(&mut self, requester: Requester, now: Instant) -> Vec<Action> {
        let Some(sales) = self.fire_sales.sales.state(now).ready() else {
            return self.lookup_failure(&FIRE_SALE, requester, unavailable(&Fetch::FireSales));
        };
        // A name of any age is better than the words of the ID, and nobody waits for the list.
        let names = self.item_list.at_any_age().map(|items| &*items.names_by_id);
        let answer = answer(
            sales,
            names,
            self.wall_time(now),
            self.settings.filtered_words(),
        );
        self.answer(requester, answer)
    }
}

struct Item {
    text: String,
    // When the sale ends, or when it starts for one that has not started.
    time: SystemTime,
}

fn answer(
    sales: &[Sale],
    names: Option<&HashMap<String, String>>,
    wall: SystemTime,
    filtered_words: &[String],
) -> CommandAnswer {
    let runs = |sale: &Sale| sale.start <= wall && wall < sale.end;
    let next = (sales.iter().map(|sale| sale.start))
        .filter(|start| *start > wall)
        .min();
    let is_on = sales.iter().any(runs);
    let (head, verb) = match is_on {
        true => ("Fire Sale", "ends"),
        false => ("Next Fire Sale", "starts"),
    };
    let mut items: Vec<Item> = (sales.iter())
        .filter(|sale| match is_on {
            true => runs(sale),
            false => Some(sale.start) == next,
        })
        .map(|sale| Item {
            text: sale.text(names),
            time: if is_on { sale.end } else { sale.start },
        })
        .collect();
    if items.is_empty() {
        return CommandAnswer::in_game("No Fire Sale right now.".into());
    }
    items.sort_by_key(|item| item.time);
    let line = |shown: usize| {
        let mut line = head.to_string();
        for group in items[..shown].chunk_by(|one, next| one.time == next.time) {
            for item in group {
                line += &format!(", {}", item.text);
            }
            let left = group[0].time.duration_since(wall).unwrap_or_default();
            line += &format!(", {verb} in {}", duration(left));
        }
        line
    };
    let fitting = (1..=items.len())
        .rev()
        .map(line)
        .find(|line| GameLine::fits_twice(&without_bold(line), filtered_words))
        .unwrap_or_else(|| line(1));
    CommandAnswer::in_game(fitting).posted_as(post(head, verb, &items))
}

// Each item on a line of its own. A time that all of them share stands after the head.
fn post(head: &str, verb: &str, items: &[Item]) -> String {
    let when = |item: &Item| format!(", {verb} <t:{}:R>", unix(item.time));
    let shared = items.iter().all(|item| item.time == items[0].time);
    let mut post = head.to_string();
    if shared {
        post += &when(&items[0]);
    }
    for item in items {
        post += &format!("\n{}", on_discord(&item.text));
        if !shared {
            post += &when(item);
        }
    }
    post
}
