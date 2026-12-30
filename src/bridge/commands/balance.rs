use std::time::Instant;

use super::chips::{NO_LINK, bold_count, chips, same_answer};
use super::fun::refused;
use super::player_commands::PlayerCommand;
use super::{CORRECTION_COOLDOWN, Definition, Invocation, OPTIONAL_PLAYER};
use crate::bridge::bold::bold;
use crate::bridge::directory::Player;
use crate::bridge::lookup_answers::AskedPlayer;
use crate::bridge::{Action, Cause, Core, Requester};

pub const BALANCE: Definition = Definition {
    cooldown: CORRECTION_COOLDOWN,
    ..chips(
        "balance",
        &["bal"],
        "Balance",
        "Show how many chips a player has",
        &[OPTIONAL_PLAYER],
        balance,
    )
};

fn balance(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let caller = invocation.caller.clone();
    let cause = Cause::command(&BALANCE, &caller);
    let asked = match core.asked_player(&BALANCE, invocation.argument(), caller) {
        Ok(AskedPlayer::Known(player)) => return core.balance_of(invocation.requester, &player),
        Ok(asked) => asked,
        Err(_) => return refused(core, invocation, |_| NO_LINK.into()),
    };
    let requester = invocation.requester;
    core.run_player_command(
        &BALANCE,
        requester,
        asked,
        PlayerCommand::Balance,
        cause,
        now,
    )
}

impl Core {
    pub(super) fn balance_of(&mut self, requester: Requester, player: &Player) -> Vec<Action> {
        let chips = bold_count(self.chips.balance(player.uuid));
        let line = format!("{} has {chips}.", bold(player.name.plain()));
        self.answer(requester, same_answer(BALANCE.title, line))
    }
}
