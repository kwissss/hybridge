use serde_json::Value;

use super::Definition;
use super::profile_lookups::lookup;
use super::skyblock::{Answer, amount};
use crate::bridge::answer_style::noun;
use crate::bridge::bold::bold;
use crate::bridge::gains::Count;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};

pub const GIFTS: Definition = lookup(
    "gifts",
    &[],
    "Gifts",
    "Show how many gifts a player gave and received",
    |core, invocation, now| {
        let lookup = Lookup::with_gains(&GIFTS, gifts_numbers, gifts_answer);
        core.start_lookup(lookup, invocation, now)
    },
);

fn gifts_numbers(member: &Value) -> [Option<u64>; 2] {
    let gifts = &member["player_stats"]["gifts"];
    [
        amount(&gifts["total_given"]),
        amount(&gifts["total_received"]),
    ]
}

fn gifts_answer(profile: &MemberProfile, [given, received]: [Count; 2]) -> Answer {
    let (player, name) = (&profile.player, &profile.profile);
    if given.number == 0 && received.number == 0 {
        return Ok(format!(
            "{player} ({name}) has given and received no gifts."
        ));
    }
    Ok(format!(
        "{} ({name}) has given {} {} and received {}.",
        bold(player),
        given.bold(),
        noun(given.number, "gift", "gifts"),
        received.bold(),
    ))
}
