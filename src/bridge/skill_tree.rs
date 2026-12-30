// What the Heart of the Mountain and the Heart of the Forest share, in the member's object of
// Hypixel's profile. A tree is "mining" or "foraging" there.
use serde_json::Value;

use super::answer_style::thousands;
use super::bold::bold;
use super::commands::skyblock::level_of;

// The key of the slot in use, in the nodes and the abilities. A profile can lack the slot.
pub(super) fn slot(member: &Value, tree: &str) -> String {
    let selected = &member["skill_tree"]["selected_skill_tree_slot"][tree];
    match selected.as_u64() {
        Some(slot @ 2..) => format!("{tree}_{slot}"),
        _ => tree.into(),
    }
}

// The perks of the slot in use, each with its level.
pub(super) fn perks<'a>(member: &'a Value, tree: &str) -> &'a Value {
    &member["skill_tree"]["nodes"][slot(member, tree)]
}

// "HotM 8, 120,000 XP to level 9", or "HotM 10" at the highest level. The totals are the experience
// of each level.
pub(super) fn level_text(short_name: &str, experience: u64, totals: &[u64]) -> String {
    let level = level_of(experience, totals);
    let text = format!("{short_name} {}", bold(level));
    match totals.get(level) {
        Some(next) => {
            let left = thousands(next - experience);
            format!("{text}, {left} XP to level {}", level + 1)
        }
        None => text,
    }
}
