use std::time::Instant;

use super::player_commands::PlayerCommand;
use super::profile_lookups::lookup;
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

// The coins are the purse, the bank, and the personal bank, and the counts are those and the total.
pub(in crate::bridge) fn networth_answer(
    player: &str,
    profile: &str,
    [purse, bank, personal]: [Option<u64>; 3],
    museum: Option<&Museum>,
    counts: &[Count],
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
        bold(shortened(counts[3].number)),
        counts[3].change(),
        shown(purse, counts[0], "unknown"),
        shown(bank, counts[1], "hidden"),
    );
    if personal.is_some_and(|coins| coins > 0) {
        line.push_str(&format!(
            ", personal bank {}",
            shown(personal, counts[2], "")
        ));
    }
    match museum {
        Some(Museum::Hidden) => line.push_str(", museum hidden"),
        Some(Museum::NotAvailable) => line.push_str(", museum not available"),
        Some(Museum::Shown(_)) | None => {}
    }
    line
}
