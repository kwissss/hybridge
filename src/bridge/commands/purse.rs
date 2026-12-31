use serde_json::Value;

use super::Definition;
use super::profile_lookups::lookup;
use super::skyblock::{Answer, amount};
use crate::bridge::answer_style::shortened;
use crate::bridge::bold::bold;
use crate::bridge::gains::Count;
use crate::bridge::lookup_answers::{Lookup, MemberProfile, ProfileData, line_with_gains};

pub const PURSE: Definition = lookup(
    "purse",
    &["bank", "coins"],
    "Purse and Bank",
    "Show the coins in a player's purse and bank",
    |core, invocation, now| {
        let numbers = |data: ProfileData| coins(data.member, data.bank).into();
        let lookup = Lookup::with_counts(&PURSE, numbers, |profile, counts, settings, _| {
            line_with_gains(counts, profile.age, settings, |counts| {
                purse_answer(profile, counts)
            })
        });
        core.start_lookup(lookup.with_falling_numbers(), invocation, now)
    },
);

// The purse, the bank, and the personal bank.
pub fn coins(member: &Value, bank: Option<u64>) -> [Option<u64>; 3] {
    let purse = amount(&member["currencies"]["coin_purse"]);
    [purse, bank, amount(&member["profile"]["bank_account"])]
}

fn purse_answer(profile: &MemberProfile, counts: &[Count]) -> Answer {
    let (player, name) = (&profile.player, &profile.profile);
    let [purse, bank, personal] = coins(&profile.member, profile.bank);
    // An empty personal bank is left out.
    let known = [purse, bank, personal.filter(|&coins| coins > 0)];
    let Some(first) = known.iter().position(Option::is_some) else {
        return Err(format!(
            "The Hypixel API shows no coins for {player} ({name}). The Banking API may be \
             off."
        ));
    };
    let shown = |index: usize, unknown: &str| {
        let Some(coins) = known[index] else {
            return unknown.into();
        };
        let mut shown = bold(shortened(coins)) + &counts[index].change();
        if index == first {
            shown.push_str(if coins == 1 { " coin" } else { " coins" });
        }
        shown
    };
    let mut line = format!(
        "{} ({name}) purse {}, bank {}",
        bold(player),
        shown(0, "unknown"),
        shown(1, "hidden")
    );
    if known[2].is_some() {
        line.push_str(&format!(", personal bank {}", shown(2, "")));
    }
    Ok(line)
}
