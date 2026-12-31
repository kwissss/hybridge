use std::time::Instant;

use super::calc_sum::{self, Refused, Sum};
use super::fun::MAX_TEXT;
use super::{Argument, CORRECTION_COOLDOWN, Category, Definition, Invocation, Kind, Level, Run};
use crate::bridge::bold::{bold, without_bold};
use crate::bridge::in_game::GameLine;
use crate::bridge::{Action, CommandAnswer, Core};

// It is useful more than fun, so the switch of the fun commands does not turn it off.
pub const CALC: Definition = Definition {
    other_names: &["calculate", "math"],
    category: Some(Category::Fun),
    arguments: &[Argument {
        name: "sum",
        description: "Numbers with +, -, *, /, and brackets",
        max_length: MAX_TEXT,
        required: true,
        kind: Kind::Sum,
    }],
    ..Definition::new(
        "calc",
        "Calculator",
        "Work out a sum, such as 64 * 2.5m",
        Level::Everyone,
        CORRECTION_COOLDOWN,
        Run::Chat(calc),
    )
};

fn calc(core: &mut Core, invocation: Invocation, _: Instant) -> Vec<Action> {
    let settings = &core.settings;
    let prefix = settings.command_prefix();
    let line = match calc_sum::read(&invocation.argument().unwrap_or_default()) {
        Ok(Sum { text, result }) => {
            let result = bold(result);
            let line = format!("{text} = {result}");
            if GameLine::fits_twice(&without_bold(&line), settings.filtered_words()) {
                line
            } else {
                result
            }
        }
        Err(Refused::NoSum) => format!("Type a sum, for example {prefix}calc 64 * 2.5m."),
        Err(Refused::TooLarge) => format!("That number is too large for {prefix}calc."),
    };
    core.answer(invocation.requester, CommandAnswer::in_game(line))
}
