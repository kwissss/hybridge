use std::time::{Duration, Instant};

use super::inactivity::{answer, link_of};
use super::{Category, Definition, GameHelp, Invocation, Level, OPTIONAL_PLAYER, Run};
use crate::bridge::{Action, Core};

pub const BACK: Definition = Definition {
    category: Some(Category::Guild),
    game_help: Some(GameHelp {
        arguments: "",
        description: "End your inactivity notice",
    }),
    arguments: &[OPTIONAL_PLAYER],
    ..Definition::new(
        "back",
        "Back",
        "End your inactivity notice, or as an officer a player's",
        Level::Everyone,
        Duration::ZERO,
        Run::Private(back),
    )
};

fn back(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let link = link_of(core, &invocation.caller);
    let player = invocation.argument();
    let officer = &invocation.display_name;
    let changed = core.end_inactivity(link, player, invocation.level, officer, now);
    answer(core, invocation.requester, BACK.title, changed)
}
