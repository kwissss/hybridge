// The skill tree of the Heart of the Mountain, in the member's object of Hypixel's profile.
use serde_json::Value;

// A profile from before the skill tree slots.
pub(super) fn is_old(member: &Value) -> bool {
    member["mining_core"]["nodes"].is_object() && !member["skill_tree"]["nodes"].is_object()
}
