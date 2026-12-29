use super::Definition;
use super::profile_lookups::lookup;
use super::skyblock::{Answer, experience};
use crate::bridge::bold::bold;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};
use crate::bridge::skill_tree::{self, level_text};

pub const HOTF: Definition = lookup(
    "hotf",
    &[],
    "Heart of the Forest",
    "Show a player's HotF level",
    |core, invocation, now| core.start_lookup(Lookup::line(&HOTF, hotf_answer), invocation, now),
);

// The total experience for each level.
const TOTALS: [u64; 8] = [0, 3_000, 12_000, 37_000, 97_000, 197_000, 347_000, 547_000];

fn hotf_answer(profile: &MemberProfile) -> Answer {
    let (player, name) = (&profile.player, &profile.profile);
    let found = &profile.member["skill_tree"]["experience"]["foraging"];
    if !found.is_number() {
        return Ok(format!("No HotF experience found for {player} ({name})."));
    }
    let level = level_text("HotF", experience(found), &TOTALS);
    let mut line = format!("{} ({name}) {level}", bold(player));
    let perks = skill_tree::perks(&profile.member, "foraging");
    let center = experience(&perks["center_of_the_forest"]);
    if center > 0 {
        line.push_str(&format!(", Center of the Forest {center}"));
    }
    Ok(line)
}
