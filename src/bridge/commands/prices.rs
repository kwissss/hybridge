use std::time::Instant;

use super::{
    Argument, CORRECTION_COOLDOWN, Category, Definition, Invocation, Kind, Level, Run, Switch,
};
use crate::bridge::answer_style::{shortened, thousands};
use crate::bridge::bold::bold;
use crate::bridge::market_prices::{Found, Market, Price};
use crate::bridge::{Action, CommandAnswer, Core, Key, Settings};

const ITEM: Argument = Argument {
    name: "item",
    description: "An item, such as Booster Cookie",
    // The longest name of an item has 54 characters.
    max_length: 100,
    required: true,
    kind: Kind::Rest,
};

pub const BAZAAR: Definition = Definition {
    name: "bz",
    aliases: &["bazaar"],
    title: "Bazaar",
    description: "Show what an item costs on the bazaar",
    category: Some(Category::SkyBlock),
    game_help: None,
    level: Level::Everyone,
    cooldown: CORRECTION_COOLDOWN,
    arguments: &[ITEM],
    run: Run::Chat(bazaar),
    limit: None,
    approval: None,
    link_hint: false,
    always_in_game: false,
    grantable: false,
    prefix_names: &[],
    second_words: &[],
    switch: None,
};

pub const AUCTIONS: Definition = Definition {
    name: "ah",
    aliases: &["lbin"],
    title: "Lowest BIN",
    description: "Show the lowest BIN of an item on the auction house",
    category: Some(Category::SkyBlock),
    game_help: None,
    level: Level::Everyone,
    cooldown: CORRECTION_COOLDOWN,
    arguments: &[ITEM],
    run: Run::Chat(auctions),
    limit: None,
    approval: None,
    link_hint: false,
    always_in_game: false,
    grantable: false,
    prefix_names: &[],
    second_words: &[],
    switch: Some(Switch {
        key: Key::AuctionPrices,
        is_on: Settings::auction_prices,
    }),
};

pub(super) const COMMANDS: &[Definition] = &[BAZAAR, AUCTIONS];

fn bazaar(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    ask(core, invocation, Market::Bazaar, now)
}

fn auctions(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    ask(core, invocation, Market::Auctions, now)
}

fn ask(core: &mut Core, invocation: Invocation, market: Market, now: Instant) -> Vec<Action> {
    if let Some(item) = invocation.argument() {
        return core.ask_price(invocation.requester, market, &item, now);
    }
    let example = match market {
        Market::Bazaar => "bz Booster Cookie",
        Market::Auctions => "ah Hyperion",
    };
    let prefix = core.settings.command_prefix();
    let hint = format!("Name an item, for example {prefix}{example}.");
    core.answer(invocation.requester, CommandAnswer::in_game(hint))
}

pub(in crate::bridge) fn price_answer(
    market: Market,
    found: &Found,
    settings: &Settings,
) -> CommandAnswer {
    let prefix = settings.command_prefix();
    let line = match found {
        Found::Price(name, price) => return priced(name, price),
        Found::Elsewhere(name) => match market {
            Market::Bazaar if settings.auction_prices() => {
                format!("{name} is not on the bazaar. Try {prefix}ah {name}.")
            }
            Market::Bazaar => format!("{name} is not on the bazaar."),
            Market::Auctions => {
                format!("{name} is not on the auction house. Try {prefix}bz {name}.")
            }
        },
        Found::Nowhere(name) => format!("Nobody sells {name} as BIN right now."),
        Found::NoItem => "No item has that name. Check the spelling.".into(),
        Found::OnlyNotHere => {
            let (here, other) = match market {
                Market::Bazaar => ("bazaar", "auction"),
                Market::Auctions => ("auction house", "bazaar"),
            };
            format!(
                "The {here} has no item with that name, and the {other} prices are not available. \
                 Try again later."
            )
        }
        Found::Unavailable(text) => text.clone(),
    };
    CommandAnswer::in_game(line)
}

fn priced(name: &str, price: &Price) -> CommandAnswer {
    let line = match price {
        Price::Bazaar { buy, sell } => {
            let short = |price: &Option<f64>| {
                price.map_or_else(|| "none".into(), |price| bold(short(price)))
            };
            format!(
                "Bazaar data for {}: insta-buy: {}, insta-sell: {}",
                bold(name),
                short(buy),
                short(sell)
            )
        }
        Price::LowestBin(price) => {
            format!("Lowest BIN for {} is {}", bold(name), bold(short(*price)))
        }
    };
    CommandAnswer::in_game(line)
}

fn tenths(price: f64) -> u64 {
    (price * 10.0).round() as u64
}

// "26.8", "205K", or "13.3M".
fn short(price: f64) -> String {
    match tenths(price) {
        tenths @ 0..10_000 => with_tenth(tenths),
        _ => shortened(price.round() as u64),
    }
}

fn with_tenth(tenths: u64) -> String {
    let whole = thousands(tenths / 10);
    match tenths % 10 {
        0 => whole,
        tenth => format!("{whole}.{tenth}"),
    }
}
