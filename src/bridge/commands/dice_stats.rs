use std::time::Instant;

use super::dice_text::{dyes, rolls, sixes, up_or_down, way_and_amount};
use super::fun::fun;
use super::player_commands::PlayerCommand;
use super::{Definition, Invocation, OPTIONAL_PLAYER};
use crate::bridge::answer_style::{plural, thousands};
use crate::bridge::bold::{bold, without_bold};
use crate::bridge::cards::GREEN;
use crate::bridge::dice::{Dice, DiceCount, ROLLS_FOR_A_PLACE, Totals};
use crate::bridge::directory::Player;
use crate::bridge::discord_text::OutsideText;
use crate::bridge::lookup_answers::AskedPlayer;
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
    let argument = invocation.argument();
    let requester = invocation.requester;
    let cause = Cause::command(&DICE_STATS, &invocation.caller);
    let asked = match core.asked_player(&DICE_STATS, argument, invocation.caller) {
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
fn dice_fact(dice: Dice, counts: &[DiceCount]) -> (String, String) {
    let name = dice.rules().name.into();
    let Some(count) = counts.iter().find(|count| count.dice == dice) else {
        return (name, "no rolls yet".into());
    };
    let expected = count.expected_sixes_in_tenths();
    let text = format!(
        "{}, {}\n{}, {}.{} expected\nDry streak: {}, longest {}\n\
         Longest win streak: {}",
        rolls(count.rolls.into()),
        up_or_down(count.profit()),
        sixes(count.sixes.into()),
        thousands(expected / 10),
        expected % 10,
        rolls(count.dry.into()),
        thousands(count.longest_dry.into()),
        thousands(count.longest_win_streak.into())
    );
    (name, text)
}

impl Core {
    pub(super) fn dice_stats_of(
        &mut self,
        requester: Requester,
        Player { uuid, name }: &Player,
    ) -> Vec<Action> {
        let counts = self.dice_stats.of(*uuid);
        if counts.is_empty() {
            let text = format!("{} has no dice rolls yet.", name.plain());
            let shown = OutsideText::from(&text).to_string();
            let card = Card::titled(DICE_STATS.title, &shown, GREEN);
            return self.answer(requester, CommandAnswer::new(text, card));
        }
        let totals = Totals::of(counts);
        let missing = u64::from(ROLLS_FOR_A_PLACE).saturating_sub(totals.rolls);
        let board = self.dice_board();
        let placed = board.iter().find(|placed| placed.uuid == *uuid);
        // The place as the line says it, and as the card does under its own label.
        let (in_line, on_card) = if let Some(placed) = placed {
            let place = format!("{} of {}", bold(placed.place), board.len());
            (format!("place {place}"), without_bold(&place))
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
        let mut facts = vec![
            ("Dice profit".to_string(), up_or_down(totals.profit)),
            ("Place on the dice board".into(), on_card),
        ];
        facts.extend(Dice::ALL.map(|dice| dice_fact(dice, counts)));
        facts.push(("Archfiend Dyes".into(), thousands(totals.sevens)));
        let title = format!("**{name}**");
        let card = Card::in_depth(GREEN, Some(*uuid), vec![title], Vec::new()).with_facts(facts);
        self.answer(requester, CommandAnswer::new(line, card))
    }
}
