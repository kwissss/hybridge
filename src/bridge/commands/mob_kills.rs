use std::collections::BTreeMap;

use serde_json::Value;

use super::skyblock::experience;

// The kills of each mob in a profile, without the total of all of them.
pub(super) fn kills_by_mob(member: &Value) -> BTreeMap<&str, u64> {
    let mut by_mob: BTreeMap<&str, u64> = BTreeMap::new();
    for (id, count) in (member["player_stats"]["kills"].as_object())
        .into_iter()
        .flatten()
    {
        if !["total", "unknown"].contains(&id.as_str()) {
            *by_mob.entry(without_level(id)).or_default() += experience(count);
        }
    }
    by_mob
}

// Of each of these mobs. None when the profile has no kills by mob.
pub(super) fn kills_of<const N: usize>(member: &Value, mobs: [&str; N]) -> [Option<u64>; N] {
    let counted = member["player_stats"]["kills"].is_object();
    let kills = kills_by_mob(member);
    mobs.map(|mob| counted.then(|| kills.get(mob).copied().unwrap_or(0)))
}

// Hypixel counts a mob under its ID, and under its ID with a level, as in zealot_enderman_55.
fn without_level(id: &str) -> &str {
    match id.rsplit_once('_') {
        Some((mob, level)) if level.bytes().all(|byte| byte.is_ascii_digit()) => mob,
        _ => id,
    }
}
