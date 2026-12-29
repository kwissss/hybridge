use std::time::{Duration, Instant};

use super::{Argument, Definition, Invocation, Kind, Level, PLAYER, Run};
use crate::bridge::{Action, Caller, Core};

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
