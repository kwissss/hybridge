// The commands that show as much as fits in the game leave room for the age of old data.
use serde_json::{Value, json};

use super::answer_ages::polarblunk_profiles;
use super::bestiary::families;
use super::worst_name_profiles::asks;
use super::worst_names::{tries_after, tries_from_old_data};
use super::*;

// The first try of the answer from fresh data, and the one from old data.
fn fresh_and_old(command: &str, member: &Value) -> [String; 2] {
    let asked = || {
        let profiles = polarblunk_profiles(member.clone());
        let profiles = fetched(Fetch::Profiles(POLARBLUNK), &profiles);
        let answers = if command.starts_with("!be ") {
            vec![families(), profiles]
        } else {
            vec![profiles]
        };
        asks("PolarBlunk", command, answers)
    };
    let (mut core, now, events) = asked();
    let fresh = tries_after(&mut core, events, now);
    let old = tries_from_old_data(asked).expect("a read");
    [fresh, old].map(|tries| {
        let [first, second] = tries.as_slice() else {
            panic!("{tries:?}");
        };
        assert!(
            second.starts_with(first.as_str()),
            "the second try is cut: {second}"
        );
        first["gc ".len()..].to_string()
    })
}

// The last teammate of the run has no name.
fn last_run() -> Value {
    let names = [
        "ExampleMember_01",
        "ExampleMember_02",
        "ExampleMember_03",
        "",
    ];
    let team = names.map(|name| {
        json!({
            "player_uuid": STEVE.as_str(),
            "display_name": format!("§6{name}§f: §cCrowd Control Specialist§b (§e50§b)"),
        })
    });
    json!([{
        "type": "KUUDRA", "tier_id": "INFERNAL", "participants": team,
        "completion_ts": (unix(wall(0)) - 720) * 1000,
    }])
}

#[test]
fn a_full_line_leaves_out_what_does_not_fit_together_with_the_age_of_old_data() {
    for (command, member, fresh, old) in [
        (
            "!deaths",
            json!({"player_stats": {"deaths": {
                "total": 1_500,
                "the_first_cause_with_a_very_long_name": 500,
                "the_second_cause_with_a_very_long_name": 400,
                "the_third_cause_with_a_very_long_name": 300,
                "the_fourth_cause_with_a_very_long_name": 200,
            }}}),
            "PolarBlunk (Apple) died 1,500 times, The First Cause With a Very Long Name 500, The Second Cause With a Very Long Name 400, The Third Cause With a Very Long Name 300, The Fourth Cause With a Very Long Name 200",
            "PolarBlunk (Apple) died 1,500 times, The First Cause With a Very Long Name 500, The Second Cause With a Very Long Name 400, The Third Cause With a Very Long Name 300 (23h old)",
        ),
        (
            "!be PolarBlunk crimson isle",
            json!({"bestiary": {
                "kills": {
                    "old_blaze_110": 9_000, "flaming_spider_80": 8_000, "magma_cube_rider_90": 7_000,
                    "charging_mushroom_cow_80": 600, "kada_knight_90": 500, "smoldering_blaze_95": 4,
                },
                "deaths": {
                    "old_blaze_110": 3, "flaming_spider_80": 1, "charging_mushroom_cow_80": 7, "kada_knight_90": 9,
                },
            }}),
            "Crimson Isle bestiary for PolarBlunk (Apple) k/d (kdr): Millennia Aged Blaze 9000/3 (3000.00) Flaming Spider 8000/1 (8000.00) Magma Cube Rider 7000/0 Mushroom Bull 600/7 (85.71) Kada Knight 500/9 (55.56)",
            "Crimson Isle bestiary for PolarBlunk (Apple) k/d (kdr): Millennia Aged Blaze 9000/3 (3000.00) Flaming Spider 8000/1 (8000.00) Magma Cube Rider 7000/0 Mushroom Bull 600/7 (85.71) (23h old)",
        ),
        (
            "!ap",
            json!({"accessory_bag_storage": {
                "highest_magical_power": 9_999,
                "selected_power": "sanguisuge",
                "tuning": {"slot_0": {
                    "health": 181, "defense": 171, "walk_speed": 161, "strength": 151,
                    "critical_damage": 141, "critical_chance": 131, "attack_speed": 121, "intelligence": 111,
                }},
            }}),
            "PolarBlunk (Apple) has 9,999 Accessory Power, power Sanguisuge, tuning +905 Health, +171 Defense, +241.5 Speed, +151 Strength, +141 Crit Damage, +26.2 Crit Chance, +36.3 Attack Speed, +222 Intelligence.",
            "PolarBlunk (Apple) has 9,999 Accessory Power, power Sanguisuge, tuning +905 Health, +171 Defense, +241.5 Speed, +151 Strength, +141 Crit Damage, +26.2 Crit Chance, +36.3 Attack Speed. (23h old)",
        ),
        (
            "!lastrun",
            json!({"dungeons": {"treasures": {"runs": last_run()}}}),
            "PolarBlunk (Apple) ran Infernal Kuudra with ExampleMember_01 (Crowd Control Specialist 50), ExampleMember_02 (Crowd Control Specialist 50), ExampleMember_03 (Crowd Control Specialist 50) and 1 more, 12m 3s ago",
            "PolarBlunk (Apple) ran Infernal Kuudra with ExampleMember_01 (Crowd Control Specialist 50), ExampleMember_02 (Crowd Control Specialist 50) and 2 more, 12m 3s ago (23h old)",
        ),
    ] {
        let shown = fresh_and_old(command, &member);
        assert_eq!(shown, [fresh, old], "{command}");
    }
}
