use std::time::Instant;

use super::prices::{ITEM, ask};
use super::{CORRECTION_COOLDOWN, Category, Definition, Invocation, Level, Run, Switch};
use crate::bridge::market_prices::Market;
use crate::bridge::{Action, Core, Key, Settings};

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

fn auctions(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    ask(core, invocation, Market::Auctions, now)
}
