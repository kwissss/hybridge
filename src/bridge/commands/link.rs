use std::time::{Duration, Instant};

use super::{Category, Definition, GameHelp, Invocation, Level, OPTIONAL_PLAYER, Run};
use crate::bridge::{Action, Caller, Core};

pub const LINK: Definition = Definition {
    name: "link",
    aliases: &[],
    title: "Link",
    description: "Link your Discord and Minecraft accounts",
    category: Some(Category::Guild),
    game_help: Some(GameHelp {
        arguments: " <code>",
        description: "Get the code with /link on Discord",
    }),
    level: Level::Everyone,
    cooldown: Duration::from_secs(10),
    arguments: &[OPTIONAL_PLAYER],
    run: Run::Private(link),
    limit: None,
    approval: None,
    link_hint: true,
    // The code in guild chat proves who owns the Minecraft account.
    always_in_game: true,
    grantable: false,
    prefix_names: &[],
    second_words: &[],
    switch: None,
};

// From the game, !link redeems a code for the account of whoever wrote it. On Discord, a player
// name links through the Hypixel profile, and none gives a code.
fn link(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let player = invocation.argument();
    match invocation.caller {
        Caller::Game(author) => core.redeem_link_code(
            author,
            &player.unwrap_or_default(),
            invocation.requester,
            now,
        ),
        Caller::Discord(member) => match player {
            Some(player) => core.start_profile_link(
                member,
                &invocation.username,
                player,
                invocation.requester,
                now,
            ),
            None => core.start_link(member, invocation.requester, now),
        },
    }
}
