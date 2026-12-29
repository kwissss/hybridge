use std::time::Instant;

use super::prices::{ITEM, ask};
use super::{CORRECTION_COOLDOWN, Category, Definition, Invocation, Level, Run};
use crate::bridge::market_prices::Market;
use crate::bridge::{Action, Core};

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

fn bazaar(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    ask(core, invocation, Market::Bazaar, now)
}
