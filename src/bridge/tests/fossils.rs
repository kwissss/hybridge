// The lookup of the fossils that a player donated. The profiles are written by hand.
use serde_json::{Value, json};

use super::answer_ages::polarblunk_profiles;
use super::live_answers::{from_both, told};
use super::skyblock_lookups::{MOJANG_POLARBLUNK, game_answer};
use super::*;

#[test]
fn fossils_shows_the_donated_ones_the_missing_ones_and_the_dust() {
    for (donated, dust, expected) in [
        (
            json!(["WEBBED", "HELIX", "UGLY", "CLUBBED", "FOOTPRINT", "SPINE"]),
            json!(409),
            "PolarBlunk (Apple) 6 of 8 fossils donated, missing Claw and Tusk, 409 dust",
        ),
        (
            json!([
                "HELIX",
                "CLAW",
                "CLUBBED",
                "FOOTPRINT",
                "TUSK",
                "UGLY",
                "WEBBED"
            ]),
            json!(12_345),
            "PolarBlunk (Apple) 7 of 8 fossils donated, missing Spine, 12,345 dust",
        ),
        (
            json!([
                "HELIX",
                "CLAW",
                "CLUBBED",
                "FOOTPRINT",
                "SPINE",
                "TUSK",
                "UGLY",
                "WEBBED"
            ]),
            json!(409),
            "PolarBlunk (Apple) all 8 fossils donated, 409 dust",
        ),
        (
            json!(["CLAW", "SPINE"]),
            json!(null),
            "PolarBlunk (Apple) 2 of 8 fossils donated, missing Helix, Clubbed, Footprint, Tusk, Ugly, and Webbed, 0 dust",
        ),
        (
            json!([]),
            json!(409),
            "PolarBlunk (Apple) 0 of 8 fossils donated, missing Helix, Claw, Clubbed, Footprint, Spine, Tusk, Ugly, and Webbed, 409 dust",
        ),
    ] {
        let member =
            json!({"glacite_player_data": {"fossils_donated": donated, "fossil_dust": dust}});
        let answer = game_answer("!fossils PolarBlunk", &polarblunk_profiles(member));
        assert_eq!(answer, expected);
    }
}

#[test]
fn fossils_says_that_it_found_none() {
    for member in [
        json!({}),
        json!({"glacite_player_data": {"mineshafts_entered": 95}}),
        json!({"glacite_player_data": {"fossils_donated": [], "fossil_dust": 0}}),
    ] {
        let answer = game_answer("!fossils PolarBlunk", &polarblunk_profiles(member));
        assert_eq!(answer, "No fossils found for PolarBlunk (Apple).");
    }
}

fn post(donated: Value) -> String {
    let member = json!({"glacite_player_data": {"fossils_donated": donated, "fossil_dust": 409}});
    let [_, asks] = from_both("!fossils PolarBlunk");
    let (mut core, now) = ready_core_with(knows_steve());
    let mut actions = core.handle(asks, now);
    let name = Fetch::UuidOfName("polarblunk".into());
    actions.extend(core.handle(fetched(name, MOJANG_POLARBLUNK), now));
    let profiles = polarblunk_profiles(member);
    actions.extend(core.handle(fetched(Fetch::Profiles(POLARBLUNK), &profiles), now));
    told(shown_over_time(&mut core, actions, now)).1
}

#[test]
fn the_bridge_channel_shows_the_player_and_the_count_of_fossils_in_bold() {
    let most = ["HELIX", "CLAW", "CLUBBED", "FOOTPRINT", "SPINE", "TUSK"];
    assert_eq!(
        post(json!(most)),
        "**PolarBlunk** (Apple) **6** of 8 fossils donated, missing Ugly and Webbed, 409 dust"
    );
    let all: Vec<&str> = most.into_iter().chain(["UGLY", "WEBBED"]).collect();
    assert_eq!(
        post(json!(all)),
        "**PolarBlunk** (Apple) **all 8** fossils donated, 409 dust"
    );
}
