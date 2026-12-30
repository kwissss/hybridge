// !traps, the Huntraps that a player has out. The profiles are written by hand.
use serde_json::{Value, json};

use super::answer_ages::polarblunk_profiles;
use super::live_answers::from_both;
use super::skyblock_lookups::told_lookup;
use super::*;

// When ready_core_with starts, in seconds.
const NOW: u64 = 1_700_000_002;

fn trap(shard: &str, seconds: i64) -> Value {
    let end = NOW.checked_add_signed(seconds).unwrap() * 1000;
    json!({"shard": shard, "capture_time": end, "placed_at": 0, "captured": false})
}

fn shown(traps: Value) -> (String, String) {
    let member = json!({"shards": {"traps": {"active_traps": traps}}});
    let [in_game, on_discord] = from_both("!traps PolarBlunk").map(|asks| {
        let (mut core, now) = ready_core_with(knows_steve());
        told_lookup(&mut core, asks, &polarblunk_profiles(member.clone()), now)
    });
    assert_eq!(in_game, on_discord);
    in_game
}

#[test]
fn the_ready_traps_come_first_and_then_the_soonest() {
    let mut caught = trap("ZEALOT", 9_000);
    caught["captured"] = true.into();
    let traps = json!([
        trap("SILENTDEPTH", 10_800),
        trap("THYST", 4_800),
        caught,
        trap("THYST", 0),
    ]);
    let (line, post) = shown(traps);
    assert_eq!(
        line,
        "gc PolarBlunk (Apple) 4 Huntraps out, Zealot ready, Thyst ready, Thyst in 1h 20m, Silentdepth in 3h"
    );
    let (thyst, silent) = (NOW + 4_800, NOW + 10_800);
    assert_eq!(
        post,
        format!(
            "**PolarBlunk** (Apple) **4** Huntraps out\nZealot **ready**\nThyst **ready**\n\
             Thyst <t:{thyst}:R>, <t:{thyst}:t>\nSilentdepth <t:{silent}:R>, <t:{silent}:t>"
        )
    );
}

// The ID of a shard can differ from its name in the game.
#[test]
fn a_trap_shows_the_name_of_the_shard_in_the_game() {
    let (line, _) = shown(json!([trap("CINDER_BAT", 60)]));
    assert_eq!(line, "gc PolarBlunk (Apple) 1 Huntrap out, Cinderbat in 1m");
}

#[test]
fn a_player_without_traps_has_none_out() {
    for traps in [json!([]), json!(null)] {
        let none = "PolarBlunk (Apple) has no Huntraps out.";
        assert_eq!(shown(traps), (format!("gc {none}"), none.into()));
    }
}
