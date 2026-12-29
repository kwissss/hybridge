use std::time::{Duration, Instant};

use super::{Definition, Invocation, Level, PLAYER, Run};
use crate::bridge::{Action, Caller, Core};

pub const UNBAN: Definition = Definition {
    name: "unban",
    aliases: &[],
    title: "Unban",
    description: "Lift a player's ban",
    category: None,
    game_help: None,
    level: Level::Officer,
    cooldown: Duration::ZERO,
    arguments: &[PLAYER],
    run: Run::Private(unban),
    limit: None,
    approval: None,
    link_hint: false,
    always_in_game: false,
    grantable: false,
    prefix_names: &[],
    second_words: &[],
    switch: None,
};

fn unban(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let Caller::Discord(officer) = invocation.caller else {
        return vec![];
    };
    let player = invocation.arguments.first().cloned().unwrap_or_default();
    core.start_unban(&player, officer, invocation.requester, now)
}
