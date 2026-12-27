use std::time::Instant;

use super::fun::fun;
use super::{Definition, Invocation, OPTIONAL_PLAYER};
use crate::bridge::answer_style::{plural, shortened, thousands};
use crate::bridge::bold::{bold, without_bold};
use crate::bridge::cards::GREEN;
use crate::bridge::dice::{Dice, DiceCount, Placed, ROLLS_FOR_A_PLACE, Totals};
use crate::bridge::directory::{Player, Unknown};
use crate::bridge::discord_text::OutsideText;
use crate::bridge::lookup_answers::AskedPlayer;
use crate::bridge::{Action, Card, CommandAnswer, Core, Requester};

pub const DICE_STATS: Definition = fun(
    "dicestats",
    &[],
    "Dice stats",
    "Show the dice stats of a player",
    &[OPTIONAL_PLAYER],
    dice_stats,
);

pub const DICE_TOP: Definition = fun(
    "dicetop",
    &[],
    "Dice top",
    "Show who won the most with the dice",
    &[],
    dice_top,
);

pub(super) const COMMANDS: &[Definition] = &[DICE_STATS, DICE_TOP];

const NO_LINK: &str = "Link your Minecraft account with /link first. Then your rolls count.";
const SHOWN: usize = 10;
const SHOWN_IN_GAME: usize = 5;

fn dice_stats(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let argument = invocation.argument();
    let requester = invocation.requester;
    let name = match core.asked_player(&DICE_STATS, argument, invocation.caller) {
        Ok(AskedPlayer::Known(player)) => return core.dice_stats_of(requester, &player),
        Ok(AskedPlayer::Named(name)) => name,
        Err(_) => return core.lookup_failure(&DICE_STATS, requester, NO_LINK.into()),
    };
    let (wait, requester) = requester.waits(false);
    core.dice_stats.finding.push(&name, requester);
    let mut actions: Vec<Action> = wait.into_iter().collect();
    actions.extend(core.find_uuid(&name, now));
    actions
}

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

fn way_and_amount(profit: i64) -> String {
    let way = if profit < 0 { "down" } else { "up" };
    format!("{way} {}", shortened(profit.unsigned_abs()))
}

fn up_or_down(profit: i64) -> String {
    format!("{} coins", way_and_amount(profit))
}

fn sixes(count: u64) -> String {
    match count {
        0 => "no sixes".into(),
        1 => "1 six".into(),
        _ => format!("{} sixes", thousands(count)),
    }
}

fn rolls(count: u64) -> String {
    match count {
        1 => plural(count, "roll"),
        _ => format!("{} rolls", thousands(count)),
    }
}

fn dyes(count: u64) -> String {
    match count {
        0 => "no dyes".into(),
        1 => "1 dye".into(),
        _ => format!("{} dyes", thousands(count)),
    }
}

fn summary(totals: &Totals) -> String {
    format!(
        "{} after {}, with {} and {}",
        up_or_down(totals.profit),
        rolls(totals.rolls),
        sixes(totals.sixes),
        dyes(totals.sevens)
    )
}

// The rolls, the profit, the luck, and the dry streaks on one of the dice.
fn dice_fact(dice: Dice, counts: &[DiceCount]) -> (String, String) {
    let name = dice.rules().name.into();
    let Some(count) = counts.iter().find(|count| count.dice == dice) else {
        return (name, "no rolls yet".into());
    };
    let expected = count.expected_sixes_in_tenths();
    let text = format!(
        "{}, {}\n{}, {}.{} expected\nDry streak: {}, longest {}",
        rolls(count.rolls.into()),
        up_or_down(count.profit()),
        sixes(count.sixes.into()),
        thousands(expected / 10),
        expected % 10,
        rolls(count.dry.into()),
        thousands(count.longest_dry.into())
    );
    (name, text)
}

impl Core {
    pub(in crate::bridge) fn dice_stats_found(
        &mut self,
        requester: Requester,
        found: Result<Player, Unknown>,
    ) -> Vec<Action> {
        match found {
            Ok(player) => self.dice_stats_of(requester, &player),
            Err(unknown) => {
                self.lookup_failure(&DICE_STATS, requester, unknown.text().plain().into())
            }
        }
    }

    fn dice_stats_of(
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

    fn dice_top_card(&self, board: &[Placed], everyone: &Totals) -> Card {
        // Discord counts a list such as "1." itself, so it would hide a shared place.
        let lines: Vec<String> = (board.iter().take(SHOWN))
            .map(|placed| {
                let name = self.shown_name(&placed.uuid);
                format!("#{} {name} · {}", placed.place, up_or_down(placed.profit))
            })
            .collect();
        let mut facts = Vec::new();
        if let [_, .., last] = board
            && last.profit < 0
        {
            let name = self.shown_name(&last.uuid);
            facts.push((
                "Biggest donor to the Archfiend".to_string(),
                format!("{name}, {}", up_or_down(last.profit)),
            ));
        }
        facts.push(("Everyone together".into(), summary(everyone)));
        Card::titled(DICE_TOP.title, &lines.join("\n"), GREEN).with_facts(facts)
    }
}
