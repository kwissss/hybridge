// The skill tree of the Heart of the Mountain, in the member's object of Hypixel's profile.
use serde_json::Value;

// A profile from before the skill tree slots.
pub(super) fn is_old(member: &Value) -> bool {
    member["mining_core"]["nodes"].is_object() && !member["skill_tree"]["nodes"].is_object()
}

// The key of the slot in use, in the nodes and the abilities. A profile can lack the slot.
pub(super) fn slot(member: &Value) -> String {
    let selected = &member["skill_tree"]["selected_skill_tree_slot"]["mining"];
    match selected.as_u64() {
        Some(slot @ 2..) => format!("mining_{slot}"),
        _ => "mining".into(),
    }
}

// The perks of the slot in use, each with its level.
pub(super) fn perks(member: &Value) -> &Value {
    &member["skill_tree"]["nodes"][slot(member)]
}
