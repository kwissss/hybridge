// The skill tree of the Heart of the Mountain, in the member's object of Hypixel's profile.
use serde_json::Value;

use super::skill_tree;

// A profile from before the skill tree slots.
pub(super) fn is_old(member: &Value) -> bool {
    member["mining_core"]["nodes"].is_object() && !member["skill_tree"]["nodes"].is_object()
}

// The perks of the slot in use, each with its level.
pub(super) fn perks(member: &Value) -> &Value {
    skill_tree::perks(member, "mining")
}
