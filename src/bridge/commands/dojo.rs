use super::Definition;
use super::profile_lookups::lookup;
use super::skyblock::{Answer, experience};
use crate::bridge::answer_style::thousands;
use crate::bridge::bold::bold;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};

pub const DOJO: Definition = lookup(
    "dojo",
    &[],
    "Dojo",
    "Show a player's scores in the Dojo",
    |core, invocation, now| core.start_lookup(Lookup::line(&DOJO, dojo_answer), invocation, now),
);

// In the order of the SkyBlock wiki. Hypixel does not document which key belongs to which test, so
// the names of the keys decide it.
const TESTS: [(&str, &str); 7] = [
    ("Force", "mob_kb"),
    ("Stamina", "wall_jump"),
    ("Mastery", "archer"),
    ("Discipline", "sword_swap"),
    ("Swiftness", "snake"),
    ("Control", "lock_head"),
    ("Tenacity", "fireball"),
];

fn dojo_answer(profile: &MemberProfile) -> Answer {
    let (player, name) = (&profile.player, &profile.profile);
    let dojo = &profile.member["nether_island_player_data"]["dojo"];
    let has_score =
        (dojo.as_object().into_iter().flatten()).any(|(key, _)| key.starts_with("dojo_points_"));
    if !has_score {
        return Ok(format!("{player} ({name}) has no Dojo scores."));
    }
    let scores = TESTS.map(|(test, key)| (test, experience(&dojo[format!("dojo_points_{key}")])));
    let total = scores.iter().map(|(_, score)| score).sum();
    let listed = scores.map(|(test, score)| format!("{test} {}", thousands(score)));
    Ok(format!(
        "{} ({name}) Dojo total {}, {}",
        bold(player),
        bold(thousands(total)),
        listed.join(", ")
    ))
}
