use std::time::{Duration, Instant};

use super::{
    Argument, Definition, GUILD_MEMBER, Invocation, Kind, Level, PLAYER, Run, failure_embed,
};
use crate::bridge::officer_actions::Officer;
use crate::bridge::{Action, Caller, Core, Requester, Response};

pub const BAN: Definition = Definition {
    name: "ban",
    aliases: &[],
    title: "Ban",
    description: "Ban a player from the guild",
    level: Level::Officer,
    cooldown: Duration::ZERO,
    arguments: &[
        GUILD_MEMBER,
        Argument {
            name: "reason",
            description: "Why the player is banned",
            max_length: 100,
            required: true,
            kind: Kind::Text,
        },
        Argument {
            name: "duration",
            description: "How long, for example 12h or 2 weeks. Without it, the ban has no end",
            max_length: 32,
            required: false,
            kind: Kind::Text,
        },
    ],
    run: Run::Private(ban),
};

pub const UNBAN: Definition = Definition {
    name: "unban",
    aliases: &[],
    title: "Unban",
    description: "Lift a player's ban",
    level: Level::Officer,
    cooldown: Duration::ZERO,
    arguments: &[PLAYER],
    run: Run::Private(unban),
};

pub(super) const COMMANDS: &[Definition] = &[BAN, UNBAN];

fn ban(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let (Caller::Discord(officer), Requester::Slash(interaction, _)) =
        (invocation.caller, invocation.requester)
    else {
        return vec![];
    };
    let officer = Officer {
        id: officer,
        name: invocation.display_name,
        level: invocation.level,
        roles: invocation.roles,
    };
    let started = core.start_ban(&invocation.arguments, officer, interaction.clone(), now);
    started.unwrap_or_else(|text| {
        vec![Action::Respond {
            interaction,
            response: Response::Embed {
                embed: failure_embed(BAN.title, &text),
                ephemeral: true,
            },
        }]
    })
}

fn unban(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let (Caller::Discord(officer), Requester::Slash(interaction, _)) =
        (invocation.caller, invocation.requester)
    else {
        return vec![];
    };
    let player = invocation.arguments.first().cloned().unwrap_or_default();
    core.start_unban(&player, officer, interaction, now)
}
