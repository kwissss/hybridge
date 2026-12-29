use std::time::{Duration, Instant};

use super::{Definition, Invocation, Level, PLAYER, Run};
use crate::bridge::{Action, Caller, Core};

pub const UNBAN: Definition = Definition {
    arguments: &[PLAYER],
    ..Definition::new(
        "unban",
        "Unban",
        "Lift a player's ban",
        Level::Officer,
        Duration::ZERO,
        Run::Private(unban),
    )
};

fn unban(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let Caller::Discord(officer) = invocation.caller else {
        return vec![];
    };
    let player = invocation.arguments.first().cloned().unwrap_or_default();
    core.start_unban(&player, officer, invocation.requester, now)
}
