use super::Definition;
use super::profile_lookups::lookup;
use super::skyblock::{Answer, experience};
use crate::bridge::bold::bold;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};

pub const TROPHY_FISH: Definition = Definition {
    other_names: &["trophy", "trophyfishing", "tfish"],
    ..lookup(
        "trophyfish",
        &["tf", "trophyfishes"],
        "Trophy Fish",
        "Show a player's trophy fish",
        |core, invocation, now| {
            core.start_lookup(
                Lookup::line(&TROPHY_FISH, trophy_fish_answer),
                invocation,
                now,
            )
        },
    )
};

const TROPHY_FISH_KINDS: usize = 18;

fn trophy_fish_answer(profile: &MemberProfile) -> Answer {
    let fish = profile.member["trophy_fish"].as_object();
    // The fish caught in a tier, one count for each kind.
    let caught = |tier: &str| -> Vec<u64> {
        (fish.into_iter().flatten())
            .filter(|(key, _)| key.ends_with(&format!("_{tier}")))
            .map(|(_, count)| experience(count))
            .filter(|&count| count > 0)
            .collect()
    };
    let tiers =
        ["Bronze", "Silver", "Gold", "Diamond"].map(|tier| (tier, caught(&tier.to_lowercase())));
    let total: u64 = tiers.iter().flat_map(|(_, counts)| counts).sum();
    // Pridge redraws a line in the exact shape of its trophy fish rule as a block, and that rule
    // takes no comma in the total.
    let mut line = format!(
        "Trophy fish for {} ({}): Total: {}",
        bold(&profile.player),
        profile.profile,
        bold(total)
    );
    for (tier, counts) in tiers {
        let kinds = counts.len();
        line.push_str(&format!(" | {tier}: {kinds}/{TROPHY_FISH_KINDS}"));
    }
    Ok(line)
}
