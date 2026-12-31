use std::time::Instant;

use super::player_commands::PlayerCommand;
use super::profile_lookups::lookup;
use super::purse::Coins;
use super::{Definition, Invocation, Switch};
use crate::bridge::answer_style::shortened;
use crate::bridge::bold::bold;
use crate::bridge::gains::Count;
use crate::bridge::networth::Museum;
use crate::bridge::{Action, Core, Key, Settings};

pub const NETWORTH: Definition = Definition {
    switch: Some(Switch {
        key: Key::Networth,
        is_on: Settings::networth,
    }),
    ..lookup(
        "networth",
        &["nw"],
        "Networth",
        "Show what a player's items, pets, and coins are worth",
        networth,
    )
};

fn networth(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let command = PlayerCommand::Networth(invocation.profile);
    core.start_player_command(&NETWORTH, invocation, command, true, now)
}

// The counts are those of the coins and the total.
pub(in crate::bridge) fn networth_answer(
    player: &str,
    profile: &str,
    coins: Coins,
    museum: Option<&Museum>,
    [purse, bank, personal, total]: [Count; 4],
) -> String {
    let shown = |coins: Option<u64>, count: Count, unknown: &str| {
        coins.map_or_else(
            || unknown.into(),
            |coins| shortened(coins) + &count.change(),
        )
    };
    let mut line = format!(
        "{} ({profile}) networth {}{}, purse {}, bank {}",
        bold(player),
        bold(shortened(total.number)),
        total.change(),
        shown(coins.purse, purse, "unknown"),
        shown(coins.bank, bank, "hidden"),
    );
    if coins.personal.is_some_and(|coins| coins > 0) {
        line.push_str(&format!(
            ", personal bank {}",
            shown(coins.personal, personal, "")
        ));
    }
    match museum {
        Some(Museum::Hidden) => line.push_str(", museum hidden"),
        Some(Museum::NotAvailable) => line.push_str(", museum not available"),
        Some(Museum::Shown(_)) | None => {}
    }
    line
}
