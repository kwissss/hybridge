use serde_json::Value;

use super::Definition;
use super::profile_lookups::lookup;
use super::skyblock::{Answer, amount};
use crate::bridge::answer_style::{noun, thousands};
use crate::bridge::bold::bold;
use crate::bridge::gains::Count;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};

pub const SHARDS: Definition = lookup(
    "shards",
    &["shard", "attributes"],
    "Shards",
    "Show a player's shards, attributes, and fusions",
    |core, invocation, now| {
        let lookup = Lookup::with_gains(&SHARDS, shards_numbers, shards_answer);
        core.start_lookup(lookup, invocation, now)
    },
);

fn shards_numbers(member: &Value) -> [Option<u64>; 1] {
    [amount(&member["shards"]["fused"])]
}

fn shards_answer(profile: &MemberProfile, [fusions]: [Count; 1]) -> Answer {
    let (player, name) = (&profile.player, &profile.profile);
    let owned = profile.member["shards"]["owned"]
        .as_array()
        .map_or(0, Vec::len) as u64;
    let stacks = profile.member["attributes"]["stacks"].as_object();
    let attributes = stacks.map_or(0, |stacks| stacks.len()) as u64;
    if owned == 0 && attributes == 0 && fusions.number == 0 {
        return Ok(format!("No shards found for {player} ({name})."));
    }
    Ok(format!(
        "{} ({name}) owns {} different {}, has {} {}, and did {} {}.",
        bold(player),
        bold(thousands(owned)),
        noun(owned, "shard", "shards"),
        bold(thousands(attributes)),
        noun(attributes, "attribute", "attributes"),
        fusions.bold(),
        noun(fusions.number, "fusion", "fusions"),
    ))
}
