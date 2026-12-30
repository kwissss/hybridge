// What the commands for chips share.
use std::time::Instant;

use super::fun::{Random, answered, fun, refused};
use super::{Argument, Category, Definition, Invocation, Kind, Switch};
use crate::bridge::answer_style::thousands;
use crate::bridge::bold::{bold, without_bold};
use crate::bridge::cards::GREEN;
use crate::bridge::directory::Player;
use crate::bridge::discord_text::OutsideText;
use crate::bridge::lookup_answers::AskedPlayer;
use crate::bridge::{Action, Card, CommandAnswer, Core, Key, Settings};

pub(super) const AMOUNT: Argument = Argument {
    name: "amount",
    description: "How many chips, or all",
    max_length: 26,
    required: true,
    kind: Kind::Text,
};

pub(super) const NO_LINK: &str =
    ", link your Minecraft account with /link first. Then you can use chips.";

pub(super) const fn chips(
    name: &'static str,
    aliases: &'static [&'static str],
    title: &'static str,
    description: &'static str,
    arguments: &'static [Argument],
    run: fn(&mut Core, Invocation, Instant) -> Vec<Action>,
) -> Definition {
    Definition {
        category: Some(Category::Chips),
        switch: Some(Switch {
            key: Key::Chips,
            is_on: Settings::chips,
        }),
        ..fun(name, aliases, title, description, arguments, run)
    }
}

// "1 chip" or "1,300 chips".
pub(super) fn count(chips: u64) -> String {
    match chips {
        1 => "1 chip".into(),
        _ => format!("{} chips", thousands(chips)),
    }
}

// The player whose chips the command uses, or None for a member without a link.
pub(super) fn owner(core: &Core, invocation: &Invocation) -> Option<Player> {
    match core.asked_player(invocation.definition, None, invocation.caller.clone()) {
        Ok(AskedPlayer::Known(player)) => Some(player),
        _ => None,
    }
}

// An answer whose card shows the same text as the line.
pub(super) fn same_answer(title: &str, line: String) -> CommandAnswer {
    let shown = OutsideText::from(without_bold(&line)).to_string();
    CommandAnswer::new(line, Card::titled(title, &shown, GREEN))
}

// Why a command takes no chips.
pub(super) enum NoStake {
    NoLink,
    NoAmount,
    TooFew(u64),
}

impl NoStake {
    // The usage is the command with the words before the amount, such as "bet flip".
    pub(super) fn hint(&self, prefix: &str, usage: &str) -> String {
        match self {
            NoStake::NoLink => NO_LINK.into(),
            NoStake::NoAmount => {
                format!(", say how many chips, such as {prefix}{usage} 100 or {prefix}{usage} all.")
            }
            NoStake::TooFew(balance) => {
                let has = count(*balance);
                format!(", you only have {has}. Get more with {prefix}daily.")
            }
        }
    }
}

// The player and the chips that the argument at this place names.
pub(super) fn stake(
    core: &Core,
    invocation: &Invocation,
    place: usize,
) -> Result<(Player, u64), NoStake> {
    let player = owner(core, invocation).ok_or(NoStake::NoLink)?;
    let balance = core.chips.balance(player.uuid);
    let text = (invocation.arguments.get(place)).map_or("", |text| text.trim());
    let chips = if text.eq_ignore_ascii_case("all") {
        balance
    } else {
        let number = text.replace(',', "").parse::<u64>().ok();
        number.filter(|chips| *chips > 0).ok_or(NoStake::NoAmount)?
    };
    // All of an empty balance is no stake.
    if chips > balance || chips == 0 {
        return Err(NoStake::TooFew(balance));
    }
    Ok((player, chips))
}

pub(super) struct Outcome {
    // What the player did, such as "flipped heads".
    pub(super) did: String,
    // How many times the stake comes back, where 0 is a loss and 1 gives the bet back.
    pub(super) times: u64,
}

pub(super) fn play(
    core: &mut Core,
    invocation: Invocation,
    usage: &str,
    place: usize,
    game: fn(&mut Random) -> Outcome,
) -> Vec<Action> {
    let (player, stake) = match stake(core, &invocation, place) {
        Ok(found) => found,
        Err(why) => return refused(core, invocation, |prefix| why.hint(prefix, usage)),
    };
    let Outcome { did, times } = game(&mut core.random);
    let returned = stake.saturating_mul(times);
    let (balance, save) = core.settle_bet(player.uuid, stake, returned);
    let result = match times {
        0 => format!("lost {}", bold(count(stake))),
        1 => "got the bet back".into(),
        _ => format!("won {}", bold(count(returned - stake))),
    };
    let rest = format!(" {did} and {result}, and now has {}.", thousands(balance));
    let mut actions = vec![save];
    actions.extend(answered(core, invocation, &rest));
    actions
}
