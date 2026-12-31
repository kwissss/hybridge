use std::time::Instant;

use super::dice_stats::DICE_STATS;
use super::dice_text::rolls;
use super::dice_top::DICE_TOP;
use super::fun::{Random, answered, fun, refused};
use super::{Argument, Definition, Invocation, Kind};
use crate::bridge::answer_style::{ordinal, shortened, thousands};
use crate::bridge::bold::bold;
use crate::bridge::dice::{Counted, Dice, Rules};
use crate::bridge::{Action, Caller, Core};

pub const DICE: Definition = Definition {
    second_words: &[("stats", &DICE_STATS), ("top", &DICE_TOP)],
    ..fun(
        "dice",
        &["roll"],
        "Dice",
        "Roll SkyBlock's Archfiend Dice",
        &[Argument {
            name: "kind",
            description: "The normal dice or the High Class one",
            max_length: 16,
            required: false,
            kind: Kind::Choice(&["normal", "high"]),
        }],
        dice,
    )
};

fn dice(core: &mut Core, invocation: Invocation, _: Instant) -> Vec<Action> {
    let kind = invocation.argument().unwrap_or_default();
    let dice = match kind.trim() {
        "" => Some(Dice::Normal),
        // Members type this for the High Class dice. The hint and the help name only high.
        kind if kind.eq_ignore_ascii_case("roll") => Some(Dice::High),
        kind => Dice::from_name(kind),
    };
    let Some(dice) = dice else {
        // Only the prefix takes the stats and the board as words after dice.
        let hint = |prefix: &str| {
            let space = if prefix == "/" { "" } else { " " };
            format!(
                ", roll with {prefix}dice or {prefix}dice high, or see {prefix}dice{space}stats \
                 and {prefix}dice{space}top."
            )
        };
        return refused(core, invocation, hint);
    };
    let rules = dice.rules();
    let side = rolled_side(&mut core.random, rules);
    let roller = match &invocation.caller {
        Caller::Game(player) => Some(player.uuid),
        Caller::Discord(member) => core.links.of_discord(*member).map(|link| link.uuid),
    };
    let counted = roller.map(|uuid| core.count_roll(uuid, dice, side));
    let result = match rules.health.get(side as usize - 1) {
        Some(health) => format!(", {} health.", bold(format!("{health:+}"))),
        None => {
            let won = match (side, &counted) {
                (6, _) => {
                    let coins = bold(shortened(rules.prize.unsigned_abs()));
                    let how = counted.as_ref().map(how_the_6_came).unwrap_or_default();
                    format!("{coins} coins{how}")
                }
                (_, Some(counted)) => dye_won(counted),
                (_, None) => format!("an {}", bold("Archfiend Dye")),
            };
            let lead = match &counted {
                Some(counted) if counted.takes_the_lead => ", and now leads the dice board",
                _ => "",
            };
            format!(" and won {won}{lead}!")
        }
    };
    let rolled = format!(" rolled a {} on the {}{result}", bold(side), rules.name);
    let mut actions: Vec<Action> = counted.map(|counted| counted.save).into_iter().collect();
    actions.extend(answered(core, invocation, &rolled));
    actions
}

pub(super) fn rolled_side(random: &mut Random, rules: &Rules) -> u32 {
    if random(rules.seven) == 0 {
        7
    } else if random(rules.six) == 0 {
        6
    } else {
        random(5) + 1
    }
}

// The first win of a streak has no text of its own.
fn win_streak(counted: &Counted) -> Option<String> {
    match counted.on_this_dice.win_streak {
        0 | 1 => None,
        2 => Some(", back-to-back".into()),
        3 => Some(", back-to-back-to-back".into()),
        wins => Some(format!(", {} in a row", thousands(wins.into()))),
    }
}

fn how_the_6_came(counted: &Counted) -> String {
    if let Some(streak) = win_streak(counted) {
        streak
    } else if counted.on_both.rolls == 1 {
        ", on their first roll ever".into()
    } else if counted.on_this_dice.rolls == 1 {
        ", on their first try".into()
    } else {
        format!(", after {} without one", rolls(counted.dry.into()))
    }
}

fn dye_won(counted: &Counted) -> String {
    let totals = &counted.on_both;
    let place = match totals.sevens {
        1 => "first".into(),
        dyes => ordinal(dyes),
    };
    let when = match totals.rolls {
        1 => "on their first roll ever".into(),
        count => format!("after {}", rolls(count)),
    };
    let streak = win_streak(counted).unwrap_or_default();
    format!("their {place} {} {when}{streak}", bold("Archfiend Dye"))
}
