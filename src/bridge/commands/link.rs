use std::time::{Duration, Instant};

use super::{
    Argument, Category, Definition, GameHelp, Invocation, Kind, Level, OPTIONAL_PLAYER, PLAYER, Run,
};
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

pub const FORCELINK: Definition = Definition {
    name: "forcelink",
    aliases: &[],
    title: "Force link",
    description: "Link a Discord member to a Minecraft account, without proof",
    category: None,
    game_help: None,
    level: Level::Admin,
    cooldown: Duration::ZERO,
    arguments: &[
        Argument {
            name: "member",
            description: "The Discord member",
            max_length: 0,
            required: true,
            kind: Kind::Member,
        },
        PLAYER,
    ],
    run: Run::Private(force_link),
    limit: None,
    approval: None,
    link_hint: false,
    always_in_game: false,
    grantable: true,
    prefix_names: &[],
    second_words: &[],
    switch: None,
};

pub(super) const COMMANDS: &[Definition] = &[LINK, UNLINK, FORCELINK];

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

fn force_link(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let Caller::Discord(admin) = invocation.caller else {
        return vec![];
    };
    let mut arguments = invocation.arguments.into_iter();
    // Discord requires the member and sends their ID.
    let Some(member) = arguments.next().and_then(|id| id.parse().ok()) else {
        return vec![];
    };
    let player = arguments.next().unwrap_or_default();
    core.force_link(admin, member, player, invocation.requester, now)
}
