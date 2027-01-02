use std::time::Instant;

use super::dice_text::{dyes, rolls, sixes, up_or_down, way_and_amount};
use super::fun::fun;
use super::{Definition, Invocation};
use crate::bridge::board_rows::BoardRow;
use crate::bridge::bold::bold;
use crate::bridge::cards::GREEN;
use crate::bridge::dice::{Placed, ROLLS_FOR_A_PLACE, Totals};
use crate::bridge::{Action, Card, CommandAnswer, Core};

pub const DICE_TOP: Definition = fun(
    "dicetop",
    &[],
    "Dice top",
    "Show who won the most with the dice",
    &[],
    dice_top,
);

const SHOWN: usize = 10;
const SHOWN_IN_GAME: usize = 5;

fn dice_top(core: &mut Core, invocation: Invocation, _: Instant) -> Vec<Action> {
    let board = core.dice_board();
    if board.is_empty() {
        let text = |prefix: &str| {
            format!(
                "Nobody has {ROLLS_FOR_A_PLACE} rolls yet. Roll with {prefix}dice for a place on \
                 the dice board."
            )
        };
        let line = text(core.settings.command_prefix());
        let card = Card::titled(DICE_TOP.title, &text("/"), GREEN);
        return core.answer(invocation.requester, CommandAnswer::new(line, card));
    }
    let everyone = core.dice_stats.everyone();
    let first: Vec<String> = (board.iter().take(SHOWN_IN_GAME))
        .map(|placed| {
            let name = core.shown_name(&placed.uuid);
            let (place, profit) = (placed.place, way_and_amount(placed.profit));
            format!("#{place} {} {profit}", bold(name.plain()))
        })
        .collect();
    let line = format!(
        "Top dice profit, {}, everyone {}",
        first.join(", "),
        way_and_amount(everyone.profit)
    );
    let card = core.dice_top_card(&board, &everyone);
    core.answer(invocation.requester, CommandAnswer::new(line, card))
}

impl Core {
    fn dice_top_card(&self, board: &[Placed], everyone: &Totals) -> Card {
        let rows: Vec<BoardRow> = (board.iter().take(SHOWN))
            .map(|placed| {
                let profit = up_or_down(placed.profit);
                self.board_row(placed.place, placed.uuid, &profit)
            })
            .collect();
        let mut facts = Vec::new();
        if let [_, .., last] = board
            && last.profit < 0
        {
            let name = self.shown_name(&last.uuid).to_string();
            facts.push(("Biggest donor to the Archfiend".to_string(), name));
        }
        facts.push(("Everyone together".into(), up_or_down(everyone.profit)));
        let mut card = (self.board_card(DICE_TOP.title, &rows, &[], Vec::new())).with_facts(facts);
        card.sections.push(format!(
            "-# {}, {}, {}",
            rolls(everyone.rolls),
            sixes(everyone.sixes),
            dyes(everyone.sevens)
        ));
        card
    }
}
