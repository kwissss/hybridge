use serde_json::Value;

use super::Definition;
use super::profile_lookups::lookup;
use super::skyblock::{Answer, amount};
use crate::bridge::answer_style::{noun, shortened};
use crate::bridge::bold::bold;
use crate::bridge::gains::Count;
use crate::bridge::lookup_answers::{Lookup, MemberProfile, ProfileData};

pub const PURSE: Definition = lookup(
    "purse",
    &["bank", "coins"],
    "Purse and Bank",
    "Show the coins in a player's purse and bank",
    |core, invocation, now| {
        let numbers = |data: ProfileData| Coins::of(data.member, data.bank).numbers();
        let lookup = Lookup::with_profile_gains(&PURSE, numbers, |profile, counts, _, _| {
            purse_answer(profile, counts)
        });
        core.start_lookup(lookup.with_falling_numbers(), invocation, now)
    },
);

// None for what the Hypixel API does not show.
#[derive(Clone, Copy)]
pub struct Coins {
    pub purse: Option<u64>,
    pub bank: Option<u64>,
    pub personal: Option<u64>,
}

impl Coins {
    pub fn of(member: &Value, bank: Option<u64>) -> Self {
        Self {
            purse: amount(&member["currencies"]["coin_purse"]),
            bank,
            personal: amount(&member["profile"]["bank_account"]),
        }
    }

    // The order of the counts in the answers.
    pub fn numbers(self) -> [Option<u64>; 3] {
        [self.purse, self.bank, self.personal]
    }
}

fn purse_answer(
    profile: &MemberProfile,
    [purse_count, bank_count, personal_count]: [Count; 3],
) -> Answer {
    let (player, name) = (&profile.player, &profile.profile);
    let coins = Coins::of(&profile.member, profile.bank);
    // An empty personal bank is left out.
    let personal = coins.personal.filter(|&coins| coins > 0);
    if coins.purse.or(coins.bank).or(personal).is_none() {
        return Err(format!(
            "The Hypixel API shows no coins for {player} ({name}). The Banking API may be \
             off."
        ));
    }
    // Only the first amount says that these are coins.
    let mut unit = true;
    let mut shown = |coins: u64, count: Count| {
        let noun = match std::mem::take(&mut unit) {
            true => noun(coins, " coin", " coins"),
            false => "",
        };
        bold(shortened(coins)) + &count.change() + noun
    };
    let purse = (coins.purse).map_or("unknown".into(), |coins| shown(coins, purse_count));
    let bank = (coins.bank).map_or("hidden".into(), |coins| shown(coins, bank_count));
    let personal = personal.map_or_else(String::new, |coins| {
        format!(", personal bank {}", shown(coins, personal_count))
    });
    Ok(format!(
        "{} ({name}) purse {purse}, bank {bank}{personal}",
        bold(player)
    ))
}
