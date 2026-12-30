use std::time::Instant;

use super::chips::{NO_LINK, chips, count, same_answer};
use super::fun::refused;
use super::player_commands::PlayerCommand;
use super::{Definition, Invocation, OPTIONAL_PLAYER};
use crate::bridge::answer_style::shortened;
use crate::bridge::bold::bold;
use crate::bridge::cards::GREEN;
use crate::bridge::directory::Player;
use crate::bridge::lookup_answers::AskedPlayer;
use crate::bridge::{Action, Card, Cause, CommandAnswer, Core, Requester};

pub const BALANCE: Definition = chips(
    "balance",
    &["bal"],
    "Balance",
    "Show how many chips a player has",
    &[OPTIONAL_PLAYER],
    balance,
);

pub const BALTOP: Definition = chips(
    "baltop",
    &[],
    "Most chips",
    "Show who has the most chips",
    &[],
    baltop,
);

const SHOWN: usize = 10;
const SHOWN_IN_GAME: usize = 5;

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

fn baltop(core: &mut Core, invocation: Invocation, _: Instant) -> Vec<Action> {
    let board = core.chip_board();
    if board.is_empty() {
        let text = |prefix: &str| format!("Nobody has used chips yet. Start with {prefix}daily.");
        let line = text(core.settings.command_prefix());
        let card = Card::titled(BALTOP.title, &text("/"), GREEN);
        return core.answer(invocation.requester, CommandAnswer::new(line, card));
    }
    let first: Vec<String> = (board.iter().take(SHOWN_IN_GAME))
        .map(|placed| {
            let name = core.shown_name(&placed.uuid);
            let (place, chips) = (placed.place, shortened(placed.balance));
            // With a name of digits, the numbers side by side would look like an IP address.
            let digits = name.plain().bytes().all(|byte| byte.is_ascii_digit());
            let at = if digits { "at " } else { "" };
            format!("#{place} {} {at}{chips}", bold(name.plain()))
        })
        .collect();
    let line = format!("Most chips, {}", first.join(", "));
    // Discord counts a list such as "1." itself, so it would hide a shared place.
    let lines: Vec<String> = (board.iter().take(SHOWN))
        .map(|placed| {
            let name = core.shown_name(&placed.uuid);
            format!("#{} {name} · {}", placed.place, count(placed.balance))
        })
        .collect();
    let card = Card::titled(BALTOP.title, &lines.join("\n"), GREEN);
    core.answer(invocation.requester, CommandAnswer::new(line, card))
}

impl Core {
    pub(super) fn balance_of(&mut self, requester: Requester, player: &Player) -> Vec<Action> {
        let chips = count(self.chips.balance(player.uuid));
        let line = format!("{} has {}.", bold(player.name.plain()), bold(chips));
        self.answer(requester, same_answer(BALANCE.title, line))
    }
}
