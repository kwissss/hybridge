use std::time::{Duration, Instant};

use super::{Category, Definition, GameHelp, Invocation, Level, OPTIONAL_PLAYER_OR_MENTION, Run};
use crate::bridge::{Action, Caller, Core};

pub const UNLINK: Definition = Definition {
    category: Some(Category::Guild),
    game_help: Some(GameHelp {
        arguments: "",
        description: "Remove your link",
    }),
    arguments: &[OPTIONAL_PLAYER_OR_MENTION],
    link_hint: true,
    ..Definition::new(
        "unlink",
        "Unlink",
        "Remove your link, or as an admin a player's link",
        Level::Everyone,
        Duration::ZERO,
        Run::Private(unlink),
    )
};

// From the game, !unlink removes the link of whoever wrote it, who owns the Minecraft account.
fn unlink(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let player = invocation.argument();
    match invocation.caller {
        Caller::Game(author) => core.unlink_found(invocation.requester, Ok(author)),
        Caller::Discord(member) => {
            core.unlink(member, invocation.level, player, invocation.requester, now)
        }
    }
}
