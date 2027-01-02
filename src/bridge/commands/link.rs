use std::time::Instant;

use super::{
    CORRECTION_COOLDOWN, Category, Definition, GameHelp, Invocation, Level, OPTIONAL_PLAYER, Run,
};
use crate::bridge::profile_links::Fallback;
use crate::bridge::{Action, Caller, CommandAnswer, Core};

pub const LINK: Definition = Definition {
    category: Some(Category::Guild),
    game_help: Some(GameHelp {
        arguments: " <code>",
        description: "Get the code with /link on Discord",
    }),
    arguments: &[OPTIONAL_PLAYER],
    link_hint: true,
    // The code in guild chat proves who owns the Minecraft account.
    always_in_game: true,
    // Only the read of a profile has one, so a code comes at once.
    starts_own_cooldown: true,
    ..Definition::new(
        "link",
        "Link",
        "Link your Discord and Minecraft accounts",
        Level::Everyone,
        CORRECTION_COOLDOWN,
        Run::Private(link),
    )
};

// From the game, !link redeems a code for the account of whoever wrote it. On Discord, a player
// name links through the Hypixel profile, and none gives a code or shows the link.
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
                Fallback::Reason,
                now,
            ),
            None if core.links.of_discord(member).is_some() => {
                let hint = CommandAnswer::on_discord(core.link_hint(member)).private();
                core.answer(invocation.requester, hint)
            }
            None => core.start_link(
                member,
                &invocation.username,
                None,
                invocation.requester,
                now,
            ),
        },
    }
}
