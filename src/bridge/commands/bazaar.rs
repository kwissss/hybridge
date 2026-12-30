use std::time::Instant;

use super::prices::{ITEM, ask};
use super::{CORRECTION_COOLDOWN, Category, Definition, Invocation, Level, Run};
use crate::bridge::market_prices::Market;
use crate::bridge::{Action, Core};

pub const BAZAAR: Definition = Definition {
    aliases: &["bazaar", "bazzar"],
    category: Some(Category::SkyBlock),
    arguments: &[ITEM],
    ..Definition::new(
        "bz",
        "Bazaar",
        "Show what an item costs on the bazaar",
        Level::Everyone,
        CORRECTION_COOLDOWN,
        Run::Chat(bazaar),
    )
};

fn bazaar(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    ask(core, invocation, Market::Bazaar, now)
}
