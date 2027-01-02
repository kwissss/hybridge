use std::time::Instant;

use super::dice_text::{dyes, rolls, sixes, up_or_down, way_and_amount};
use super::fun::{AfterName, fun, named_answer};
use super::player_commands::{AskedPlayer, PlayerCommand};
use super::{Definition, Invocation, OPTIONAL_PLAYER};
use crate::bridge::answer_style::{noun, plural, thousands};
use crate::bridge::bold::bold;
use crate::bridge::cards::GREEN;
use crate::bridge::dice::{Dice, DiceCount, ROLLS_FOR_A_PLACE, Totals};
use crate::bridge::directory::Player;
use crate::bridge::{Action, Card, Cause, CommandAnswer, Core, Requester};

pub const DICE_STATS: Definition = fun(
    "dicestats",
    &[],
    "Dice stats",
    "Show the dice stats of a player",
    &[OPTIONAL_PLAYER],
    dice_stats,
);

const NO_LINK: &str = "Link your Minecraft account with /link first. Then your rolls count.";

fn dice_stats(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let asked = core.asked_player(&DICE_STATS, &invocation);
    let requester = invocation.requester;
    let cause = Cause::command(&DICE_STATS, &invocation.caller);
    let asked = match asked {
        Ok(AskedPlayer::Known(player)) => return core.dice_stats_of(requester, &player),
        Ok(asked) => asked,
        Err(_) => return core.lookup_failure(&DICE_STATS, requester, NO_LINK.into()),
    };
    core.run_player_command(
        &DICE_STATS,
        requester,
        asked,
        PlayerCommand::DiceStats,
        cause,
        now,
    )
}

// The rolls, the profit, the luck, and the streaks on one of the dice.
fn dice_part(dice: Dice, counts: &[DiceCount]) -> String {
    let name = dice.rules().name;
    let Some(count) = counts.iter().find(|count| count.dice == dice) else {
        return format!("**{name}**\nNo rolls yet.");
    };
    let expected = count.expected_sixes_in_tenths();
    let sixes = match count.sixes {
        0 => "No sixes".into(),
        some => sixes(some.into()),
    };
    format!(
        "**{name}**\n{}, {}\n{sixes}, {}.{} expected\nDry streak {}, longest {}\n\
         Longest win streak {}",
        rolls(count.rolls.into()),
        up_or_down(count.profit()),
        thousands(expected / 10),
        expected % 10,
        rolls(count.dry.into()),
        thousands(count.longest_dry.into()),
        thousands(count.longest_win_streak.into())
    )
}

impl Core {
    pub(super) fn dice_stats_of(
        &mut self,
        requester: Requester,
        Player { uuid, name }: &Player,
    ) -> Vec<Action> {
        let counts = self.dice_stats.of(*uuid);
        if counts.is_empty() {
            let rest = AfterName {
                has_result: false,
                ..AfterName::result(" has no dice rolls yet.")
            };
            let answer = named_answer(name.plain(), Some(*uuid), rest, GREEN);
            return self.answer(requester, answer);
        }
        let totals = Totals::of(counts);
        let missing = u64::from(ROLLS_FOR_A_PLACE).saturating_sub(totals.rolls);
        let board = self.dice_board();
        let placed = board.iter().find(|placed| placed.uuid == *uuid);
        let (in_line, on_card) = if let Some(placed) = placed {
            let place = format!("{} of {}", bold(placed.place), board.len());
            let on_card = format!("#{} of {} on the dice board", placed.place, board.len());
            (format!("place {place}"), on_card)
        } else {
            let more = format!("{} for a place", plural(missing, "more roll"));
            (more.clone(), more)
        };
        let line = format!(
            "{} {} coins, {}, {}, {}, {in_line}",
            bold(name.plain()),
            bold(way_and_amount(totals.profit)),
            rolls(totals.rolls),
            sixes(totals.sixes),
            dyes(totals.sevens)
        );
        let profit = way_and_amount(totals.profit);
        let mut first = format!("**{name}** is **{profit}** coins.\n{on_card}");
        if totals.sevens > 0 {
            let dyes = noun(totals.sevens, "Archfiend Dye", "Archfiend Dyes");
            first.push_str(&format!(", {} {dyes}", thousands(totals.sevens)));
        }
        let parts = Dice::ALL.map(|dice| dice_part(dice, counts));
        let sections = std::iter::once(first).chain(parts).collect();
        let card = Card::in_depth(GREEN, Some(*uuid), sections, Vec::new());
        self.answer(requester, CommandAnswer::new(line, card))
    }
}
