use std::time::Instant;

use super::chips::{AMOUNT, Outcome, chips_command, play};
use super::dice::rolled_side;
use super::fun::{Random, refused};
use super::{Argument, Definition, Invocation, Kind};
use crate::bridge::bold::bold;
use crate::bridge::dice::Dice;
use crate::bridge::{Action, Core};

pub const BET: Definition = chips_command(
    "bet",
    &[],
    "Bet",
    "Bet chips on a coin flip or the High Class Archfiend Dice",
    &[
        Argument {
            name: "game",
            description: "A coin flip, or the High Class dice",
            max_length: 16,
            required: true,
            kind: Kind::Choice(&["flip", "high"]),
        },
        AMOUNT,
    ],
    bet,
);

// With the chances of the High Class dice, 94.9% of the chips that players bet come back.
const TIMES_FOR_A_6: u64 = 14;
const TIMES_FOR_A_7: u64 = 50;

fn bet(core: &mut Core, invocation: Invocation, _: Instant) -> Vec<Action> {
    let game = invocation.argument().unwrap_or_default();
    match game.to_ascii_lowercase().as_str() {
        "flip" => play(core, invocation, "bet flip", 1, flip),
        "high" => play(core, invocation, "bet high", 1, high),
        _ => refused(core, invocation, |prefix| {
            format!(", bet with {prefix}bet flip 100 or {prefix}bet high 100.")
        }),
    }
}

fn flip(random: &mut Random) -> Outcome {
    let (side, times) = if random(2) == 0 {
        ("heads", 2)
    } else {
        ("tails", 0)
    };
    Outcome {
        did: format!("flipped {}", bold(side)),
        times,
    }
}

fn high(random: &mut Random) -> Outcome {
    let rules = Dice::High.rules();
    let side = rolled_side(random, rules);
    let (did, times) = match side {
        7 => ("hit the jackpot with", TIMES_FOR_A_7),
        6 => ("rolled", TIMES_FOR_A_6),
        _ => ("rolled", 0),
    };
    Outcome {
        did: format!("{did} a {} on the {}", bold(side), rules.name),
        times,
    }
}
