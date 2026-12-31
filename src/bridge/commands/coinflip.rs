use std::time::Instant;

use super::fun::{answered, fun};
use super::{Definition, Invocation};
use crate::bridge::bold::bold;
use crate::bridge::{Action, Core};

pub const COINFLIP: Definition = Definition {
    other_names: &["flip"],
    ..fun(
        "coinflip",
        &["coin"],
        "Coinflip",
        "Flip a coin",
        &[],
        coinflip,
    )
};

fn coinflip(core: &mut Core, invocation: Invocation, _: Instant) -> Vec<Action> {
    let side = if (core.random)(2) == 0 {
        "heads"
    } else {
        "tails"
    };
    answered(core, invocation, &format!(" flipped {}.", bold(side)))
}
