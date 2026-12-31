use std::cmp::Reverse;

use serde_json::Value;

use super::Definition;
use super::profile_lookups::lookup;
use super::skyblock::{Answer, kinds};
use crate::bridge::answer_style::noun;
use crate::bridge::bold::bold;
use crate::bridge::gains::Count;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};

pub const TREES: Definition = lookup(
    "trees",
    &["tree", "treegifts"],
    "Tree Gifts",
    "Show how many Tree Gifts a player got",
    |core, invocation, now| {
        let lookup = Lookup::with_gains(&TREES, trees_numbers, trees_answer);
        core.start_lookup(lookup, invocation, now)
    },
);

const TREE_NAMES: [&str; 3] = ["Fig", "Mangrove", "Helix"];

fn trees_numbers(member: &Value) -> [Option<u64>; 3] {
    kinds(
        &member["foraging"]["tree_gifts"],
        TREE_NAMES.map(str::to_uppercase),
    )
}

fn trees_answer(profile: &MemberProfile, counts: [Count; 3]) -> Answer {
    let (player, name) = (&profile.player, &profile.profile);
    let total: Count = counts.into_iter().sum();
    if total.number == 0 {
        return Ok(format!("No Tree Gifts found for {player} ({name})."));
    }
    let mut trees: Vec<(&str, Count)> = TREE_NAMES.into_iter().zip(counts).collect();
    trees.sort_by_key(|(_, count)| Reverse(count.number));
    let trees: Vec<String> = (trees.iter())
        .map(|(tree, count)| format!("{tree} {count}"))
        .collect();
    Ok(format!(
        "{} ({name}) {} {}, {}",
        bold(player),
        total.bold(),
        noun(total.number, "Tree Gift", "Tree Gifts"),
        trees.join(", ")
    ))
}
