use std::time::{Duration, Instant};

use super::{
    Argument, Definition, GUILD_MEMBER, Invocation, Kind, Level, ModerationCommand, PLAYER, Run,
    failure_card,
};
use crate::bridge::{Action, Caller, Core, Requester};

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
            description: "The reason",
            max_length: 100,
            required: true,
            kind: Kind::Text,
        },
        Argument {
            name: "duration",
            description: "How long, such as 12h or 2 weeks. Empty for forever",
            max_length: 32,
            required: false,
            kind: Kind::Text,
        },
    ],
    run: Run::Officer(ban),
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

fn ban(core: &mut Core, command: ModerationCommand, now: Instant) -> Vec<Action> {
    let ModerationCommand {
        arguments,
        asker,
        reply,
        ..
    } = command;
    let refused = reply.clone();
    let started = core.start_ban(&arguments, asker, reply, now);
    started.unwrap_or_else(|text| {
        let answer = core.answer_officer(refused, failure_card(BAN.title, &text));
        answer.into_iter().collect()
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
