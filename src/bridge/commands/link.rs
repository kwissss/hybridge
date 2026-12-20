use std::time::{Duration, Instant};

use super::{Argument, Definition, Invocation, Kind, Level, OPTIONAL_PLAYER, PLAYER, Run};
use crate::bridge::{Action, Caller, Core};

pub const LINK: Definition = Definition {
    name: "link",
    aliases: &[],
    title: "Link",
    description: "Link your Discord account to your Minecraft account",
    level: Level::Everyone,
    cooldown: Duration::from_secs(10),
    arguments: &[OPTIONAL_PLAYER],
    run: Run::Private(link),
};

pub const UNLINK: Definition = Definition {
    name: "unlink",
    aliases: &[],
    title: "Unlink",
    description: "Remove your link, or as an admin a player's link",
    level: Level::Everyone,
    cooldown: Duration::ZERO,
    arguments: &[OPTIONAL_PLAYER],
    run: Run::Private(unlink),
};

pub const FORCELINK: Definition = Definition {
    name: "forcelink",
    aliases: &[],
    title: "Force link",
    description: "Link a Discord member to a Minecraft account, without proof",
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
        Caller::Discord(member) => match (invocation.requester.into_interaction(), player) {
            (Some(interaction), Some(player)) => {
                core.start_profile_link(member, &invocation.username, player, interaction, now)
            }
            (Some(interaction), None) => core.start_link(member, interaction, now),
            (None, _) => vec![],
        },
    }
}

// From the game, !unlink removes the link of whoever wrote it, who owns the Minecraft account.
fn unlink(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let player = invocation.argument();
    match invocation.caller {
        Caller::Game(author) => core.unlink_found(invocation.requester, Ok(author), now),
        Caller::Discord(member) => match invocation.requester.into_interaction() {
            Some(interaction) => core.unlink(member, invocation.level, player, interaction, now),
            None => vec![],
        },
    }
}

fn force_link(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let (Some(interaction), Caller::Discord(admin)) =
        (invocation.requester.into_interaction(), invocation.caller)
    else {
        return vec![];
    };
    let mut arguments = invocation.arguments.into_iter();
    // Discord requires the member and sends their ID.
    let Some(member) = arguments.next().and_then(|id| id.parse().ok()) else {
        return vec![];
    };
    let player = arguments.next().unwrap_or_default();
    core.force_link(admin, member, player, interaction, now)
}
