// The lookup of a player's faction on the Crimson Isle. The profiles are written by hand.
use serde_json::{Value, json};

use super::answer_ages::polarblunk_profiles;
use super::live_answers::from_both;
use super::skyblock_lookups::told_lookup;
use super::*;

// The line in the game and the text in the bridge channel, which are the same for a command from
// the game and from Discord.
fn shown(data: Value) -> (String, String) {
    let member = json!({"nether_island_player_data": data});
    let [in_game, on_discord] = from_both("!faction PolarBlunk").map(|asks| {
        let (mut core, now) = ready_core_with(knows_steve());
        told_lookup(&mut core, asks, &polarblunk_profiles(member.clone()), now)
    });
    assert_eq!(in_game, on_discord);
    in_game
}

#[test]
fn faction_shows_the_faction_and_the_reputation_with_both() {
    for (data, game, discord) in [
        (
            json!({"selected_faction": "mages", "mages_reputation": 4200.0, "barbarians_reputation": -1300.0}),
            "gc PolarBlunk (Apple) is with the Mages, Mage reputation 4,200, Barbarian reputation -1,300.",
            "**PolarBlunk** (Apple) is with the **Mages**, Mage reputation **4,200**, Barbarian reputation **-1,300**.",
        ),
        (
            json!({"selected_faction": "barbarians", "mages_reputation": -1.5, "barbarians_reputation": 12_000.9}),
            "gc PolarBlunk (Apple) is with the Barbarians, Mage reputation -1, Barbarian reputation 12,000.",
            "**PolarBlunk** (Apple) is with the **Barbarians**, Mage reputation **-1**, Barbarian reputation **12,000**.",
        ),
        (
            json!({"selected_faction": "mages", "barbarians_reputation": -0.5}),
            "gc PolarBlunk (Apple) is with the Mages, Mage reputation 0, Barbarian reputation 0.",
            "**PolarBlunk** (Apple) is with the **Mages**, Mage reputation **0**, Barbarian reputation **0**.",
        ),
    ] {
        let (line, post) = shown(data);
        assert_eq!((line.as_str(), post.as_str()), (game, discord));
    }
}

#[test]
fn a_profile_without_a_known_faction_has_joined_none() {
    for data in [
        json!(null),
        json!({"mages_reputation": 100, "barbarians_reputation": 50}),
        json!({"selected_faction": null}),
        json!({"selected_faction": "piglins", "mages_reputation": 100}),
    ] {
        let none = "PolarBlunk (Apple) has joined no faction.";
        assert_eq!(shown(data), (format!("gc {none}"), none.into()));
    }
}
