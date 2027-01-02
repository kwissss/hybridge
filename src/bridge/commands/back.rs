use std::time::{Duration, Instant};

use super::inactivity::{answer, link_of};
use super::player_commands::AskedPlayer;
use super::{Category, Definition, GameHelp, Invocation, Level, OPTIONAL_PLAYER_OR_MENTION, Run};
use crate::bridge::mentions::mentioned_in;
use crate::bridge::{Action, Caller, Core};

pub const BACK: Definition = Definition {
    category: Some(Category::Guild),
    game_help: Some(GameHelp {
        arguments: "",
        description: "End your inactivity notice",
    }),
    arguments: &[OPTIONAL_PLAYER_OR_MENTION],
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
    let mut player = invocation.named_player();
    if let Caller::Discord(_) = invocation.caller
        && let Some(member) = mentioned_in(&BACK, &invocation.arguments)
    {
        match core.links.of_discord(member) {
            Some(link) => player = Some(AskedPlayer::Known(core.player_of_link(link))),
            None if invocation.level >= Level::Officer => {
                return core.refuse_unlinked(BACK.title, member, invocation.requester);
            }
            // The level refuses it.
            None => {}
        }
    }
    let officer = (&invocation.caller, invocation.display_name.as_str());
    let changed = core.end_inactivity(link, player, invocation.level, officer, now);
    answer(core, invocation.requester, changed)
}
