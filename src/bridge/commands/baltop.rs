use std::time::Instant;

use super::chips::{chips, count};
use super::daily::DAILY;
use super::{Definition, Invocation};
use crate::bridge::answer_style::shortened;
use crate::bridge::bold::bold;
use crate::bridge::cards::GREEN;
use crate::bridge::{Action, Card, CommandAnswer, Core};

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

fn baltop(core: &mut Core, invocation: Invocation, _: Instant) -> Vec<Action> {
    let board = core.chip_board();
    if board.is_empty() {
        let daily = DAILY.is_on(&core.settings);
        let text = |prefix: &str| {
            let start = if daily {
                format!(" Start with {prefix}daily.")
            } else {
                String::new()
            };
            format!("Nobody has used chips yet.{start}")
        };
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
    let line = format!("Most chips of those who used them, {}", first.join(", "));
    // Discord counts a list such as "1." itself, so it would hide a shared place.
    let lines: Vec<String> = (board.iter().take(SHOWN))
        .map(|placed| {
            let name = core.shown_name(&placed.uuid);
            format!("#{} {name} · {}", placed.place, count(placed.balance))
        })
        .collect();
    let text = format!(
        "{}\n-# Only players who have earned or used chips are on the board.",
        lines.join("\n")
    );
    let card = Card::titled(BALTOP.title, &text, GREEN);
    core.answer(invocation.requester, CommandAnswer::new(line, card))
}
