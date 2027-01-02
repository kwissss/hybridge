use std::time::{Duration, Instant};

use super::{Definition, Invocation, Level, PLAYER_OR_MENTION, Run};
use crate::bridge::mentions::{mention, unlinked};
use crate::bridge::typed_uuids::UuidCommand;
use crate::bridge::{Action, Caller, CommandAnswer, Core, PlayerUuid};

pub const UNBAN: Definition = Definition {
    arguments: &[PLAYER_OR_MENTION],
    untitled_refusal: true,
    ..Definition::new(
        "unban",
        "Unban",
        "Lift a player's ban",
        Level::Officer,
        Duration::ZERO,
        Run::Private(unban),
    )
};

fn unban(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let Caller::Discord(officer) = invocation.caller else {
        return vec![];
    };
    let player = invocation.arguments.first().cloned().unwrap_or_default();
    let requester = invocation.requester;
    if let Some(uuid) = PlayerUuid::typed(&player) {
        return match core.player_with(uuid) {
            Some(player) => core.unban_found(officer, requester, Ok(player)),
            None => core.wait_for_name(uuid, UuidCommand::Unban { officer, requester }, now),
        };
    }
    let Some(member) = mention(&player) else {
        return core.start_unban(&player, officer, requester, now);
    };
    match core.links.of_discord(member) {
        Some(link) => core.unban_found(officer, requester, Ok(core.player_of_link(link))),
        None => {
            let card = core.refusal(unlinked(&format!("<@{member}>")));
            core.answer(requester, CommandAnswer::on_discord(card).private())
        }
    }
}
