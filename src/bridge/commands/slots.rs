use std::time::Instant;

use super::chips::{AMOUNT, Outcome, chips_command, play};
use super::fun::Random;
use super::{Definition, Invocation};
use crate::bridge::bold::bold;
use crate::bridge::{Action, Core};

pub const SLOTS: Definition = chips_command(
    "slots",
    &["slot"],
    "Slots",
    "Bet chips on the slots",
    &[AMOUNT],
    slots,
);

// Each reel stops at each symbol with the same chance. Three of one symbol return the bet this
// many times, and two return it once, so 94.9% of the chips that players bet come back.
const SYMBOLS: [(&str, u64); 6] = [
    ("Coal", 5),
    ("Iron", 10),
    ("Gold", 15),
    ("Redstone", 20),
    ("Emerald", 25),
    ("Diamond", 40),
];

fn slots(core: &mut Core, invocation: Invocation, _: Instant) -> Vec<Action> {
    play(core, invocation, "slots", 0, spin)
}

fn spin(random: &mut Random) -> Outcome {
    let [first, second, third] = [(); 3].map(|()| SYMBOLS[random(6) as usize]);
    let times = if first == second && second == third {
        first.1
    } else if first == second || second == third || first == third {
        1
    } else {
        0
    };
    Outcome {
        did: format!(
            "spun {}, {}, {}",
            bold(first.0),
            bold(second.0),
            bold(third.0)
        ),
        times,
    }
}
