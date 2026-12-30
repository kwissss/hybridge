use super::Definition;
use super::profile_lookups::{listed, lookup};
use super::skyblock::{Answer, api_off, experience};
use crate::bridge::answer_style::thousands;
use crate::bridge::bold::bold;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};
use crate::bridge::setting_fields::capitalized;

pub const ESSENCE: Definition = lookup(
    "essence",
    &["ess"],
    "Essence",
    "Show a player's essence",
    |core, invocation, now| {
        core.start_lookup(Lookup::line(&ESSENCE, essence_answer), invocation, now)
    },
);

fn essence_answer(profile: &MemberProfile) -> Answer {
    let essence = &profile.member["currencies"]["essence"];
    // The Inventory API covers the essence too, so a profile without both has it turned off.
    if essence.is_null() && profile.member["inventory"]["inv_contents"].is_null() {
        return Err(api_off("Inventory", &profile.player, &profile.profile));
    }
    let mut types: Vec<(String, u64)> = (essence.as_object().into_iter().flatten())
        .map(|(key, kind)| {
            let name = capitalized(&key.to_lowercase().replace('_', " "));
            (name, experience(&kind["current"]))
        })
        .filter(|(_, count)| *count > 0)
        .collect();
    types.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    let (player, name) = (&profile.player, &profile.profile);
    if types.is_empty() {
        return Ok(format!("{player} ({name}) has no essence."));
    }
    let counts: Vec<(String, String)> = (types.into_iter())
        .map(|(name, count)| (name, thousands(count)))
        .collect();
    // Pridge shows a line with ": " as a Discord message.
    Ok(format!("{} ({name}) essence, {}", bold(player), listed(&counts)).replace(": ", " - "))
}
