use serde_json::Value;

use super::Definition;
use super::profile_lookups::lookup;
use super::skyblock::experience;
use crate::bridge::CommandAnswer;
use crate::bridge::bold::bold;
use crate::bridge::gains::{Count, line_and_text};
use crate::bridge::lookup_answers::{Lookup, MemberProfile, ProfileData};

pub const TROPHY_FISH: Definition = Definition {
    other_names: &["trophy", "trophyfishing", "tfish"],
    ..lookup(
        "trophyfish",
        &["tf", "trophyfishes"],
        "Trophy Fish",
        "Show a player's trophy fish",
        |core, invocation, now| {
            let total = |data: ProfileData| vec![total(data.member)];
            let lookup = Lookup::with_counts(&TROPHY_FISH, total, |profile, counts, _, _| {
                let line = |counts: &[Count]| Ok(trophy_fish_line(profile, counts[0]));
                let (line, text) = line_and_text(counts, |_| false, line)?;
                Ok(CommandAnswer::in_game(line).posted_as(text))
            });
            core.start_lookup(lookup, invocation, now)
        },
    )
};

const TROPHY_FISH_KINDS: usize = 18;

const TIERS: [&str; 4] = ["Bronze", "Silver", "Gold", "Diamond"];

// The fish caught in a tier, one count for each kind.
fn caught(member: &Value, tier: &str) -> Vec<u64> {
    let ending = format!("_{}", tier.to_lowercase());
    (member["trophy_fish"].as_object().into_iter().flatten())
        .filter(|(key, _)| key.ends_with(&ending))
        .map(|(_, count)| experience(count))
        .filter(|&count| count > 0)
        .collect()
}

fn total(member: &Value) -> Option<u64> {
    let caught = TIERS.iter().flat_map(|tier| caught(member, tier));
    (member["trophy_fish"].is_object()).then(|| caught.sum())
}

// Pridge redraws a line in the exact shape of its trophy fish rule as a block, and that rule takes
// only digits in the total, so no comma and no gain.
fn trophy_fish_line(profile: &MemberProfile, total: Count) -> String {
    let mut line = format!(
        "Trophy fish for {} ({}): Total: {}{}",
        bold(&profile.player),
        profile.profile,
        bold(total.number),
        total.gain()
    );
    for tier in TIERS {
        let kinds = caught(&profile.member, tier).len();
        line.push_str(&format!(" | {tier}: {kinds}/{TROPHY_FISH_KINDS}"));
    }
    line
}
