use super::Definition;
use super::guild::{GuildInput, LineError, Reply, officer, plain};
use crate::bridge::in_game::GameLine;

pub const SLOW: Definition = officer(
    "slow",
    "Slow Chat",
    "Turn slow chat on or off, with 10 seconds between messages",
    &[],
    plain("g slow", slow_line, slowed),
);

fn slow_line(_: &mut GuildInput) -> Result<GameLine, LineError> {
    Ok(GameLine::fixed("g slow"))
}

fn slowed(reply: &Reply) -> bool {
    reply.by_bridge
        && (reply.line.contains(" enabled the chat throttle!")
            || reply.line.contains(" disabled the chat throttle!"))
}
