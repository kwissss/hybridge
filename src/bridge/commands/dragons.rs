use super::Definition;
use super::profile_lookups::lookup;
use super::skyblock::{Answer, experience};
use crate::bridge::answer_style::{noun, shortened, thousands};
use crate::bridge::bold::bold;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};

pub const DRAGONS: Definition = lookup(
    "dragons",
    &["dragon"],
    "Dragons",
    "Show a player's Summoning Eyes and most damage to a dragon",
    |core, invocation, now| {
        core.start_lookup(Lookup::line(&DRAGONS, dragons_answer), invocation, now)
    },
);

fn dragons_answer(profile: &MemberProfile) -> Answer {
    let (player, name) = (&profile.player, &profile.profile);
    let fights = &profile.member["player_stats"]["end_island"]["dragon_fight"];
    let eyes = experience(&fights["summoning_eyes_contributed"]["total"]);
    let dragons = experience(&fights["amount_summoned"]["total"]);
    let damage = experience(&fights["most_damage"]["best"]);
    if eyes == 0 && damage == 0 {
        return Ok(format!("No dragon fights found for {player} ({name})."));
    }
    let mut line = format!(
        "{} ({name}) placed {} {} for {} {}",
        bold(player),
        bold(thousands(eyes)),
        noun(eyes, "Summoning Eye", "Summoning Eyes"),
        bold(thousands(dragons)),
        noun(dragons, "dragon", "dragons"),
    );
    if damage > 0 {
        line.push_str(&format!(", most damage to one {}", bold(shortened(damage))));
    }
    Ok(format!("{line}."))
}
