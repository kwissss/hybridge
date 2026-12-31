use std::cmp::Reverse;

use super::Definition;
use super::profile_lookups::lookup;
use super::skyblock::{Answer, experience};
use crate::bridge::answer_style::{noun, thousands};
use crate::bridge::bold::bold;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};

pub const TREES: Definition = lookup(
    "trees",
    &["tree", "treegifts"],
    "Tree Gifts",
    "Show how many Tree Gifts a player got",
    |core, invocation, now| core.start_lookup(Lookup::line(&TREES, trees_answer), invocation, now),
);

const TREE_NAMES: [&str; 3] = ["Fig", "Mangrove", "Helix"];

fn trees_answer(profile: &MemberProfile) -> Answer {
    let (player, name) = (&profile.player, &profile.profile);
    let gifts = &profile.member["foraging"]["tree_gifts"];
    let mut trees = TREE_NAMES.map(|tree| (tree, experience(&gifts[tree.to_uppercase()])));
    let total: u64 = trees.iter().map(|(_, count)| count).sum();
    if total == 0 {
        return Ok(format!("No Tree Gifts found for {player} ({name})."));
    }
    trees.sort_by_key(|(_, count)| Reverse(*count));
    let trees = trees.map(|(tree, count)| format!("{tree} {}", thousands(count)));
    Ok(format!(
        "{} ({name}) {} {}, {}",
        bold(player),
        bold(thousands(total)),
        noun(total, "Tree Gift", "Tree Gifts"),
        trees.join(", ")
    ))
}
