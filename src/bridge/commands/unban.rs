use std::time::{Duration, Instant};

use super::{Definition, Invocation, Level, PLAYER_OR_MENTION, Run};
use crate::bridge::mentions::mention;
use crate::bridge::{Action, Caller, Core};

pub const UNBAN: Definition = Definition {
    arguments: &[PLAYER_OR_MENTION],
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
    let Some(member) = mention(&player) else {
        return core.start_unban(&player, officer, requester, now);
    };
    match core.links.of_discord(member) {
        Some(link) => core.unban_found(officer, requester, Ok(core.player_of_link(link))),
        None => core.refuse_unlinked(UNBAN.title, member, requester),
    }
}
