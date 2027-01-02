use std::time::{Duration, Instant};

use super::approval_cards::RequestWords;
use super::{Argument, Definition, Kind, Level, MEMBER_OR_UUID, ModerationCommand, Run};
use crate::bridge::limits::DailyLimit;
use crate::bridge::{Action, Core, Settings};

pub const BAN: Definition = Definition {
    arguments: &[
        MEMBER_OR_UUID,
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
    limit: Some(DailyLimit::Ban),
    approval: Some(Settings::ban_approval),
    request: Some(&RequestWords {
        asks: "Ban",
        noun: "ban",
        doing: "Banning",
        done: "banned",
        place: " from the guild",
    }),
    ..Definition::new(
        "ban",
        "Ban",
        "Ban a player from the guild",
        Level::Officer,
        Duration::ZERO,
        Run::Officer(ban),
    )
};

fn ban(core: &mut Core, command: ModerationCommand, now: Instant) -> Vec<Action> {
    let ModerationCommand {
        arguments,
        player,
        asker,
        reply,
        ..
    } = command;
    let refused = reply.clone();
    let started = core.start_ban(&arguments, player, asker, reply, now);
    started.unwrap_or_else(|text| {
        let card = core.refusal(text.as_str());
        let answer = core.answer_officer(refused, card);
        answer.into_iter().collect()
    })
}
