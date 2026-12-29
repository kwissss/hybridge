use std::time::{Duration, Instant};

use super::{Category, Definition, GameHelp, Invocation, Level, OPTIONAL_PLAYER, Run};
use crate::bridge::{Action, Caller, Core};

pub const UNLINK: Definition = Definition {
    name: "unlink",
    aliases: &[],
    title: "Unlink",
    description: "Remove your link, or as an admin a player's link",
    category: Some(Category::Guild),
    game_help: Some(GameHelp {
        arguments: "",
        description: "Remove your link",
    }),
    level: Level::Everyone,
    cooldown: Duration::ZERO,
    arguments: &[OPTIONAL_PLAYER],
    run: Run::Private(unlink),
    limit: None,
    approval: None,
    link_hint: true,
    always_in_game: false,
    grantable: false,
    prefix_names: &[],
    second_words: &[],
    switch: None,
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
