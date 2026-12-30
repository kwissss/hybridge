use serde_json::Value;

use super::Definition;
use super::profile_lookups::lookup;
use super::skyblock::{Answer, experience};
use crate::bridge::answer_style::shortened;
use crate::bridge::bold::bold;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};

pub const PURSE: Definition = lookup(
    "purse",
    &["bank", "coins"],
    "Purse and Bank",
    "Show the coins in a player's purse and bank",
    |core, invocation, now| core.start_lookup(Lookup::line(&PURSE, purse_answer), invocation, now),
);

// The purse, and the personal bank unless it is empty.
pub(super) fn own_coins(member: &Value) -> (Option<u64>, Option<u64>) {
    let coins = |value: &Value| value.is_number().then(|| experience(value));
    let purse = coins(&member["currencies"]["coin_purse"]);
    let personal = coins(&member["profile"]["bank_account"]).filter(|&coins| coins > 0);
    (purse, personal)
}

fn purse_answer(profile: &MemberProfile) -> Answer {
    let (purse, personal) = own_coins(&profile.member);
    let (player, name) = (&profile.player, &profile.profile);
    let known = [purse, profile.bank, personal];
    let Some(first) = known.iter().position(Option::is_some) else {
        return Err(format!(
            "The Hypixel API shows no coins for {player} ({name}). The Banking API may be \
             off."
        ));
    };
    let shown = |index: usize, unknown: &str| match known[index] {
        Some(coins) if index == first => {
            let noun = if coins == 1 { "coin" } else { "coins" };
            format!("{} {noun}", bold(shortened(coins)))
        }
        Some(coins) => bold(shortened(coins)),
        None => unknown.into(),
    };
    let mut line = format!(
        "{} ({name}) purse {}, bank {}",
        bold(player),
        shown(0, "unknown"),
        shown(1, "hidden")
    );
    if personal.is_some() {
        line.push_str(&format!(", personal bank {}", shown(2, "")));
    }
    Ok(line)
}
