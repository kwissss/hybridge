use std::time::Instant;

use super::player_commands::PlayerCommand;
use super::profile_lookups::{lookup, own_coins};
use super::{Definition, Invocation, Switch};
use crate::bridge::answer_style::shortened;
use crate::bridge::bold::bold;
use crate::bridge::lookup_answers::NO_API_KEY;
use crate::bridge::lookups::Profile;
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

pub(super) const COMMANDS: &[Definition] = &[NETWORTH];

fn networth(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let argument = invocation.argument();
    let requester = invocation.requester;
    let player = match core.asked_player(&NETWORTH, argument, invocation.caller) {
        Ok(player) => player,
        Err(text) => return core.lookup_failure(&NETWORTH, requester, text),
    };
    if !core.settings.lookups() {
        return core.lookup_failure(&NETWORTH, requester, NO_API_KEY.into());
    }
    core.run_player_command(&NETWORTH, requester, player, PlayerCommand::Networth, now)
}

pub(in crate::bridge) struct Coins {
    pub purse: Option<u64>,
    // None while the profile hides it.
    pub bank: Option<u64>,
    // None without coins in it.
    pub personal_bank: Option<u64>,
}

impl Coins {
    pub fn of(profile: &Profile) -> Self {
        let (purse, personal_bank) = own_coins(&profile.member);
        Self {
            purse,
            bank: profile.bank,
            personal_bank,
        }
    }
}

pub(in crate::bridge) fn networth_answer(
    player: &str,
    profile: &str,
    coins: &Coins,
    museum: Option<&Museum>,
    total: f64,
) -> String {
    let shown = |coins: Option<u64>, unknown: &str| coins.map_or_else(|| unknown.into(), shortened);
    let mut line = format!(
        "{} ({profile}) networth {}, purse {}, bank {}",
        bold(player),
        bold(shortened(total.round() as u64)),
        shown(coins.purse, "unknown"),
        shown(coins.bank, "hidden"),
    );
    if let Some(personal) = coins.personal_bank {
        line.push_str(&format!(", personal bank {}", shortened(personal)));
    }
    match museum {
        Some(Museum::Hidden) => line.push_str(", museum hidden"),
        Some(Museum::NotAvailable) => line.push_str(", museum not available"),
        Some(Museum::Shown(_)) | None => {}
    }
    line
}
