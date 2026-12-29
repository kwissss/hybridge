use super::Definition;
use super::profile_lookups::lookup;
use super::skyblock::{Answer, experience};
use crate::bridge::answer_style::thousands;
use crate::bridge::bold::bold;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};

pub const FISHING: Definition = lookup(
    "fishing",
    &[],
    "Fishing",
    "Show what a player fished",
    |core, invocation, now| {
        core.start_lookup(Lookup::line(&FISHING, fishing_answer), invocation, now)
    },
);

fn fishing_answer(profile: &MemberProfile) -> Answer {
    let (player, name) = (&profile.player, &profile.profile);
    let stats = &profile.member["player_stats"];
    let fished = &stats["items_fished"];
    // player_stats has sea_creature_kills too, but it does not match the bestiary.
    let sea_creatures = &stats["pets"]["milestone"]["sea_creatures_killed"];
    let parts: Vec<String> = [
        (&fished["total"], "catch", "catches"),
        (sea_creatures, "sea creature", "sea creatures"),
        (&fished["treasure"], "treasure", "treasures"),
        (
            &fished["large_treasure"],
            "large treasure",
            "large treasures",
        ),
        (&fished["trophy_frog"], "trophy frog", "trophy frogs"),
    ]
    .into_iter()
    .map(|(count, one, many)| (experience(count), one, many))
    .filter(|(count, ..)| *count > 0)
    .map(|(count, one, many)| {
        let noun = if count == 1 { one } else { many };
        format!("{} {noun}", bold(thousands(count)))
    })
    .collect();
    if parts.is_empty() {
        return Ok(format!("No catches found for {player} ({name})."));
    }
    Ok(format!("{} ({name}) {}", bold(player), parts.join(", ")))
}
