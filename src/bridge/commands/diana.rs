use super::Definition;
use super::profile_lookups::lookup;
use super::skyblock::{Answer, experience};
use crate::bridge::answer_style::{noun, thousands};
use crate::bridge::bold::bold;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};

pub const DIANA: Definition = lookup(
    "diana",
    &[],
    "Mythological Ritual",
    "Show how many burrows a player dug, and the finished chains",
    |core, invocation, now| core.start_lookup(Lookup::line(&DIANA, diana_answer), invocation, now),
);

fn diana_answer(profile: &MemberProfile) -> Answer {
    let (player, name) = (&profile.player, &profile.profile);
    let mythos = &profile.member["player_stats"]["mythos"];
    let burrows = experience(&mythos["burrows_dug_next"]["total"]);
    let chains = experience(&mythos["burrows_chains_complete"]["total"]);
    if burrows == 0 {
        return Ok(format!("{player} ({name}) has dug no burrows."));
    }
    Ok(format!(
        "{} ({name}) dug {} {} and finished {} {}.",
        bold(player),
        bold(thousands(burrows)),
        noun(burrows, "burrow", "burrows"),
        bold(thousands(chains)),
        noun(chains, "chain", "chains"),
    ))
}
