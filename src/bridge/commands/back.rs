use std::time::{Duration, Instant};

use super::inactivity::{answer, link_of};
use super::{Category, Definition, GameHelp, Invocation, Level, OPTIONAL_PLAYER, Run};
use crate::bridge::{Action, Core};

pub const BACK: Definition = Definition {
    name: "back",
    aliases: &[],
    title: "Back",
    description: "End your inactivity notice, or as an officer a player's",
    category: Some(Category::Guild),
    game_help: Some(GameHelp {
        arguments: "",
        description: "End your inactivity notice",
    }),
    level: Level::Everyone,
    cooldown: Duration::ZERO,
    arguments: &[OPTIONAL_PLAYER],
    run: Run::Private(back),
    limit: None,
    approval: None,
    link_hint: false,
    always_in_game: false,
    grantable: false,
    prefix_names: &[],
    second_words: &[],
    switch: None,
};

fn back(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let link = link_of(core, &invocation.caller);
    let player = invocation.argument();
    let officer = &invocation.display_name;
    let changed = core.end_inactivity(link, player, invocation.level, officer, now);
    answer(core, invocation.requester, BACK.title, changed)
}
