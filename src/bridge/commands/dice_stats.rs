use std::time::Instant;

use super::fun::fun;
use super::skyblock::and_list;
use super::{Definition, Invocation, OPTIONAL_PLAYER};
use crate::bridge::answer_style::{plural, shortened, thousands};
use crate::bridge::cards::GREEN;
use crate::bridge::dice::{Dice, DiceCount, Placed, ROLLS_FOR_A_PLACE, Totals};
use crate::bridge::directory::{Player, Unknown};
use crate::bridge::discord_text::OutsideText;
use crate::bridge::lookup_answers::AskedPlayer;
use crate::bridge::member_list::Membership;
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
const SHOWN_IN_GAME: usize = 3;

fn dice_stats(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let argument = invocation.argument();
    let requester = invocation.requester;
    let name = match core.asked_player(&DICE_STATS, argument, invocation.caller) {
        Ok(AskedPlayer::Known(player)) => return core.dice_stats_of(requester, &player, now),
        Ok(AskedPlayer::Named(name)) => name,
        Err(_) => return core.lookup_failure(&DICE_STATS, requester, NO_LINK.into(), now),
    };
    let (wait, requester) = requester.waits(false);
    core.dice_stats.finding.push(&name, requester);
    let mut actions: Vec<Action> = wait.into_iter().collect();
    actions.extend(core.find_uuid(&name, now));
    actions
}

fn dice_top(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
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
        return core.answer(invocation.requester, CommandAnswer::new(line, card), now);
    }
    let guild = core.dice_stats.guild();
    let first: Vec<String> = (board.iter().take(SHOWN_IN_GAME))
        .map(|placed| {
            let name = core.shown_name(&placed.uuid);
            format!("{} {}", name.plain(), up_or_down(placed.profit))
        })
        .collect();
    let line = format!(
        "The dice board starts with {}. The guild is {}.",
        and_list(&first),
        up_or_down(guild.profit)
    );
    let card = core.dice_top_card(&board, &guild);
    core.answer(invocation.requester, CommandAnswer::new(line, card), now)
}

fn up_or_down(profit: i64) -> String {
    let way = if profit < 0 { "down" } else { "up" };
    format!("{way} {} coins", shortened(profit.unsigned_abs()))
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

fn summary(totals: &Totals) -> String {
    let dyes = match totals.sevens {
        0 => "no dyes".into(),
        1 => "1 dye".into(),
        dyes => format!("{} dyes", thousands(dyes)),
    };
    format!(
        "{} after {}, with {} and {dyes}",
        up_or_down(totals.profit),
        rolls(totals.rolls),
        sixes(totals.sixes)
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
        now: Instant,
    ) -> Vec<Action> {
        match found {
            Ok(player) => self.dice_stats_of(requester, &player, now),
            Err(unknown) => {
                self.lookup_failure(&DICE_STATS, requester, unknown.text().plain().into(), now)
            }
        }
    }

    fn dice_stats_of(
        &mut self,
        requester: Requester,
        Player { uuid, name }: &Player,
        now: Instant,
    ) -> Vec<Action> {
        let counts = self.dice_stats.of(*uuid);
        if counts.is_empty() {
            let text = format!("{} has no dice rolls yet.", name.plain());
            let shown = OutsideText::from(&text).to_string();
            let card = Card::titled(DICE_STATS.title, &shown, GREEN);
            return self.answer(requester, CommandAnswer::new(text, card), now);
        }
        let totals = Totals::of(counts);
        let missing = u64::from(ROLLS_FOR_A_PLACE).saturating_sub(totals.rolls);
        let board = self.dice_board();
        let placed = board.iter().find(|placed| placed.uuid == *uuid);
        // The place as the line says it, and as the card does under its own label.
        let place = if let Some(placed) = placed {
            let place = format!("{} of {}", placed.place, board.len());
            Some((format!("place {place}"), place))
        } else if self.membership(*uuid) == Membership::Outside {
            None
        } else {
            let more = format!(
                "{missing} more {} for a place",
                if missing == 1 { "roll" } else { "rolls" }
            );
            Some((more.clone(), more))
        };
        let mut facts = vec![("Dice profit".to_string(), up_or_down(totals.profit))];
        let mut line = format!("{} is {}", name.plain(), summary(&totals));
        if let Some((in_line, on_card)) = place {
            line.push_str(&format!(", {in_line}"));
            facts.push(("Place in the guild".into(), on_card));
        }
        line.push('.');
        facts.extend(Dice::ALL.map(|dice| dice_fact(dice, counts)));
        facts.push(("Archfiend Dyes".into(), thousands(totals.sevens)));
        let title = format!("**{name}**");
        let card = Card::in_depth(GREEN, Some(*uuid), vec![title], Vec::new()).with_facts(facts);
        self.answer(requester, CommandAnswer::new(line, card), now)
    }

    fn dice_top_card(&self, board: &[Placed], guild: &Totals) -> Card {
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
        facts.push(("The whole guild".into(), summary(guild)));
        Card::titled(DICE_TOP.title, &lines.join("\n"), GREEN).with_facts(facts)
    }
}
