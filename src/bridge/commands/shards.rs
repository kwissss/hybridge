use super::Definition;
use super::profile_lookups::lookup;
use super::skyblock::{Answer, experience};
use crate::bridge::answer_style::{noun, thousands};
use crate::bridge::bold::bold;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};

pub const SHARDS: Definition = lookup(
    "shards",
    &["shard", "attributes"],
    "Shards",
    "Show a player's shards, attributes, and fusions",
    |core, invocation, now| {
        core.start_lookup(Lookup::line(&SHARDS, shards_answer), invocation, now)
    },
);

fn shards_answer(profile: &MemberProfile) -> Answer {
    let (player, name) = (&profile.player, &profile.profile);
    let shards = &profile.member["shards"];
    let owned = shards["owned"].as_array().map_or(0, Vec::len) as u64;
    let stacks = profile.member["attributes"]["stacks"].as_object();
    let attributes = stacks.map_or(0, |stacks| stacks.len()) as u64;
    let fusions = experience(&shards["fused"]);
    if owned == 0 && attributes == 0 && fusions == 0 {
        return Ok(format!("No shards found for {player} ({name})."));
    }
    Ok(format!(
        "{} ({name}) owns {} different {}, has {} {}, and did {} {}.",
        bold(player),
        bold(thousands(owned)),
        noun(owned, "shard", "shards"),
        bold(thousands(attributes)),
        noun(attributes, "attribute", "attributes"),
        bold(thousands(fusions)),
        noun(fusions, "fusion", "fusions"),
    ))
}
