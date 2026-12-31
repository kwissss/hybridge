use super::Definition;
use super::profile_lookups::lookup;
use super::skyblock::{Answer, experience};
use crate::bridge::answer_style::shortened;
use crate::bridge::bold::bold;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};

pub const DAMAGE: Definition = lookup(
    "damage",
    &["dmg"],
    "Highest damage",
    "Show the highest damage that a player dealt",
    |core, invocation, now| {
        core.start_lookup(Lookup::line(&DAMAGE, damage_answer), invocation, now)
    },
);

fn damage_answer(profile: &MemberProfile) -> Answer {
    let (player, name) = (&profile.player, &profile.profile);
    let stats = &profile.member["player_stats"];
    let hits: Vec<String> = [
        ("highest_damage", "hit"),
        ("highest_critical_damage", "critical hit"),
    ]
    .into_iter()
    .map(|(field, hit)| (experience(&stats[field]), hit))
    .filter(|(damage, _)| *damage > 0)
    .map(|(damage, hit)| format!("{} as the highest {hit}", bold(shortened(damage))))
    .collect();
    if hits.is_empty() {
        return Ok(format!("No damage found for {player} ({name})."));
    }
    Ok(format!(
        "{} ({name}) dealt {}.",
        bold(player),
        hits.join(", ")
    ))
}
