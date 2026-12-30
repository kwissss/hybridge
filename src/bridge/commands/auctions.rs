use std::time::Instant;

use super::prices::{ITEM, ask};
use super::{CORRECTION_COOLDOWN, Category, Definition, Invocation, Level, Run, Switch};
use crate::bridge::market_prices::Market;
use crate::bridge::{Action, Core, Key, Settings};

pub const AUCTIONS: Definition = Definition {
    aliases: &["lbin", "bin", "lowestbin"],
    category: Some(Category::SkyBlock),
    arguments: &[ITEM],
    switch: Some(Switch {
        key: Key::AuctionPrices,
        is_on: Settings::auction_prices,
    }),
    ..Definition::new(
        "ah",
        "Lowest BIN",
        "Show the lowest BIN of an item on the auction house",
        Level::Everyone,
        CORRECTION_COOLDOWN,
        Run::Chat(auctions),
    )
};

fn auctions(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    ask(core, invocation, Market::Auctions, now)
}
