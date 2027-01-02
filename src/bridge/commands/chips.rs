// What the commands for chips share.
use std::time::Instant;

use super::daily::DAILY;
use super::fun::{AfterName, Random, answer, fun, refused};
use super::{Argument, Category, Definition, Invocation, Kind, Switch};
use crate::bridge::answer_style::thousands;
use crate::bridge::bold::bold;
use crate::bridge::cards::{GREEN, RED, YELLOW};
use crate::bridge::directory::Player;
use crate::bridge::{Action, Core, Key, Settings};

pub(super) const AMOUNT: Argument = Argument {
    name: "amount",
    description: "How many chips, or all",
    max_length: 26,
    required: true,
    kind: Kind::Text,
};

pub(super) const NO_LINK: &str =
    ", link your Minecraft account with /link first. Then you can use chips.";

pub(super) const fn chips_command(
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

fn noun(chips: u64) -> &'static str {
    if chips == 1 { "chip" } else { "chips" }
}

// "1 chip" or "1,300 chips".
pub(super) fn count(chips: u64) -> String {
    format!("{} {}", thousands(chips), noun(chips))
}

// The same with the number in bold, for a result.
pub(super) fn bold_count(chips: u64) -> String {
    format!("{} {}", bold(thousands(chips)), noun(chips))
}

// An answer about a change of the chips, with what the player did, such as " got 250 chips". The
// line in the game ends with the new balance, and Discord has it in small text.
pub(super) fn with_balance(did: &str, balance: u64) -> AfterName {
    AfterName {
        line: format!("{did}, and now has {}.", thousands(balance)),
        small: Some(format!("now has {}.", count(balance))),
        ..AfterName::result(&format!("{did}."))
    }
}

// Why a command takes no chips.
pub(super) enum NoStake {
    NoLink,
    NoAmount,
    TooFew { balance: u64, daily: bool },
}

impl NoStake {
    pub(super) fn too_few(core: &Core, player: &Player) -> Self {
        NoStake::TooFew {
            balance: core.chips.balance(player.uuid),
            daily: DAILY.is_on(&core.settings),
        }
    }

    // The usage is the command with the words before the amount, such as "bet flip".
    pub(super) fn hint(&self, prefix: &str, usage: &str) -> String {
        match self {
            NoStake::NoLink => NO_LINK.into(),
            NoStake::NoAmount => {
                format!(", say how many chips, such as {prefix}{usage} 100 or {prefix}{usage} all.")
            }
            NoStake::TooFew { balance, daily } => {
                let has = count(*balance);
                let more = if *daily {
                    format!(" Get more with {prefix}daily.")
                } else {
                    String::new()
                };
                format!(", you only have {has}.{more}")
            }
        }
    }
}

// A comma counts only in front of three digits, so 10,00 is not read as 1,000.
fn typed_amount(text: &str) -> Option<u64> {
    let grouped = text.split_once(',').is_none_or(|(first, rest)| {
        (1..=3).contains(&first.len()) && rest.split(',').all(|group| group.len() == 3)
    });
    let number = text.replace(',', "").parse().ok();
    number.filter(|chips| grouped && *chips > 0)
}

// The player who asks, and the chips that the argument at this index names.
pub(super) fn stake(
    core: &Core,
    invocation: &Invocation,
    amount_at: usize,
) -> Result<(Player, u64), NoStake> {
    let player = (core.player_of_caller(&invocation.caller)).ok_or(NoStake::NoLink)?;
    let balance = core.chips.balance(player.uuid);
    let text = (invocation.arguments.get(amount_at)).map_or("", |text| text.trim());
    let chips = if text.eq_ignore_ascii_case("all") {
        balance
    } else {
        typed_amount(text).ok_or(NoStake::NoAmount)?
    };
    // All of an empty balance is no stake.
    if chips > balance || chips == 0 {
        return Err(NoStake::too_few(core, &player));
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
    amount_at: usize,
    game: fn(&mut Random) -> Outcome,
) -> Vec<Action> {
    let (player, stake) = match stake(core, &invocation, amount_at) {
        Ok(found) => found,
        Err(why) => return refused(core, invocation, |prefix| why.hint(prefix, usage)),
    };
    let Outcome { did, times } = game(&mut core.random);
    let returned = stake.saturating_mul(times);
    let (balance, save) = core.settle_bet(player.uuid, stake, returned);
    let (result, color) = match times {
        0 => (format!("lost {}", bold_count(stake)), RED),
        1 => ("got the bet back".into(), YELLOW),
        _ => (format!("won {}", bold_count(returned - stake)), GREEN),
    };
    let rest = with_balance(&format!(" {did} and {result}"), balance);
    let mut actions = vec![save];
    actions.extend(answer(core, invocation, rest, color));
    actions
}
