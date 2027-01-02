use serde_json::Value;

use super::Definition;
use super::profile_lookups::lookup;
use super::skyblock::{Answer, amount};
use crate::bridge::answer_style::noun;
use crate::bridge::bold::bold;
use crate::bridge::gains::Count;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};

pub const FAIRY_SOULS: Definition = Definition {
    other_names: &["fairysoul"],
    ..lookup(
        "fairysouls",
        &[],
        "Fairy Souls",
        "Show how many Fairy Souls a player found",
        |core, invocation, now| {
            let lookup = Lookup::with_gains(&FAIRY_SOULS, souls_found, souls_answer);
            core.start_lookup(lookup, invocation, now)
        },
    )
};

fn souls_found(member: &Value) -> [Option<u64>; 1] {
    [amount(&member["fairy_soul"]["total_collected"])]
}

fn souls_answer(profile: &MemberProfile, [souls]: [Count; 1]) -> Answer {
    let (player, name) = (&profile.player, &profile.profile);
    if souls.number == 0 {
        return Ok(format!("{player} ({name}) has found no Fairy Souls."));
    }
    Ok(format!(
        "{} ({name}) has found {} {}.",
        bold(player),
        souls.bold(),
        noun(souls.number, "Fairy Soul", "Fairy Souls"),
    ))
}
