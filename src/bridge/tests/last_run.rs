// !lastrun. The runs are written by hand, in the shape that issue #565 describes.
use serde_json::{Value, json};

use super::answer_ages::polarblunk_profiles;
use super::live_answers::from_both;
use super::profiles::{body, profile, selected};
use super::skyblock_lookups::{game_answer, told_lookup};
use super::*;

const NOW: u64 = 1_800_000_000;
const MINUTE: u64 = 60;
const POLARBLUNKS_NAME: &str = "§bPolarBlunk§f: §eArcher§b (§e50§b)";

// The player of the lookup, and others with these display names.
fn team(others: &[&str]) -> Value {
    let own = json!({"player_uuid": POLARBLUNK.as_str(), "display_name": POLARBLUNKS_NAME});
    let others = (others.iter().zip(1..)).map(|(name, index): (_, u32)| {
        json!({"player_uuid": format!("{index:032x}"), "display_name": name})
    });
    Value::Array(others.chain([own]).collect())
}

fn dungeon(kind: &str, floor: u64, ended: u64, others: &[&str]) -> Value {
    json!({
        "type": "DUNGEON",
        "completion_ts": ended * 1000,
        "dungeon_type": kind,
        "dungeon_tier": floor,
        "participants": team(others),
    })
}

fn kuudra(tier: &str, ended: u64, others: &[&str]) -> Value {
    json!({
        "type": "KUUDRA",
        "completion_ts": ended * 1000,
        "tier_id": tier,
        "participants": team(others),
    })
}

fn with_runs(runs: &[Value]) -> Value {
    json!({"dungeons": {"treasures": {"runs": runs}}})
}

// The line in the game, and the text in the bridge channel.
fn shown_for(asks: Event, member: Value) -> (String, String) {
    let start = settings().with_wall_start(unix_time(NOW - 3));
    let kept = seen_members(&[(STEVE, "Steve", NOW), (POLARBLUNK, "PolarBlunk", NOW)]);
    let (mut core, now) = settled_core_with((start, kept));
    told_lookup(&mut core, asks, &polarblunk_profiles(member), now)
}

fn game_line(runs: &[Value]) -> String {
    let asks = line("Guild > [VIP] Steve [Member]: !lastrun PolarBlunk");
    let (line, _) = shown_for(asks, with_runs(runs));
    line.strip_prefix("gc ").unwrap().into()
}

const ALEX: &str = "§6Alex§f: §eMage§b (§e50§b)";
const SAM: &str = "§aSam_1§f: §eTank§b (§e48§b)";

#[test]
fn lastrun_shows_the_run_the_other_players_and_when_it_ended() {
    let ended = NOW - 12 * MINUTE;
    let master = "master_catacombs";
    for (run, line, post) in [
        (
            dungeon(master, 7, ended, &[ALEX, SAM]),
            "PolarBlunk (Apple) ran M7 with Alex (Mage 50), Sam_1 (Tank 48), 12m ago",
            "**PolarBlunk** (Apple) ran **M7** with Alex (Mage 50), Sam\\_1 (Tank 48)",
        ),
        (
            kuudra(
                "INFERNAL",
                ended,
                &["§bAlex§f: §cSpecialist", "§aSam_1§f: §cCrowd Control"],
            ),
            "PolarBlunk (Apple) ran Infernal Kuudra with Alex (Specialist), Sam_1 (Crowd Control), 12m ago",
            "**PolarBlunk** (Apple) ran **Infernal Kuudra** with Alex (Specialist), Sam\\_1 (Crowd Control)",
        ),
        (
            dungeon("catacombs", 7, ended, &[]),
            "PolarBlunk (Apple) ran F7 alone, 12m ago",
            "**PolarBlunk** (Apple) ran **F7** alone",
        ),
        (
            dungeon("catacombs", 0, ended, &[]),
            "PolarBlunk (Apple) ran the Entrance alone, 12m ago",
            "**PolarBlunk** (Apple) ran the **Entrance** alone",
        ),
    ] {
        for asks in from_both("!lastrun PolarBlunk") {
            assert_eq!(
                shown_for(asks, with_runs(std::slice::from_ref(&run))),
                (format!("gc {line}"), format!("{post}, <t:{ended}:R>"))
            );
        }
    }
}

#[test]
fn lastrun_says_alone_only_when_the_list_holds_the_player_and_nobody_else() {
    let ended = NOW - 12 * MINUTE;
    let run = |participants: Value| {
        let mut run = dungeon("catacombs", 7, ended, &[]);
        run["participants"] = participants;
        run
    };
    let without_team = "PolarBlunk (Apple) ran F7, 12m ago";
    for (label, participants, expected) in [
        (
            "only the player",
            team(&[]),
            "PolarBlunk (Apple) ran F7 alone, 12m ago",
        ),
        ("no list", json!(null), without_team),
        ("an empty list", json!([]), without_team),
        ("another player without a name", team(&[""]), without_team),
        ("a name of color codes", team(&["§6§f"]), without_team),
        (
            "a class without a name",
            team(&["§6§f: §eMage§b (§e50§b)"]),
            without_team,
        ),
        ("a colon alone", team(&["§6§f: "]), without_team),
    ] {
        assert_eq!(game_line(&[run(participants)]), expected, "{label}");
    }
    let mut no_field = run(json!(null));
    no_field.as_object_mut().unwrap().remove("participants");
    let mut no_name = run(team(&[ALEX]));
    no_name["participants"][0]
        .as_object_mut()
        .unwrap()
        .remove("display_name");
    for run in [&no_field, &no_name] {
        for asks in from_both("!lastrun PolarBlunk") {
            assert_eq!(
                shown_for(asks, with_runs(std::slice::from_ref(run))),
                (
                    format!("gc {without_team}"),
                    format!("**PolarBlunk** (Apple) ran **F7**, <t:{ended}:R>")
                )
            );
        }
    }
}

#[test]
fn lastrun_counts_the_other_players_without_a_name() {
    let ended = NOW - 12 * MINUTE;
    for (names, line, post) in [
        (
            &["", SAM][..],
            "with Sam_1 (Tank 48) and 1 more",
            "with Sam\\_1 (Tank 48) and 1 more",
        ),
        (
            &[ALEX, "§6§f: §eMage§b (§e50§b)", SAM, "§6"],
            "with Alex (Mage 50), Sam_1 (Tank 48) and 2 more",
            "with Alex (Mage 50), Sam\\_1 (Tank 48) and 2 more",
        ),
    ] {
        for asks in from_both("!lastrun PolarBlunk") {
            let run = dungeon("catacombs", 7, ended, names);
            assert_eq!(
                shown_for(asks, with_runs(&[run])),
                (
                    format!("gc PolarBlunk (Apple) ran F7 {line}, 12m ago"),
                    format!("**PolarBlunk** (Apple) ran **F7** {post}, <t:{ended}:R>")
                )
            );
        }
    }
}

#[test]
fn lastrun_shows_each_floor_and_each_tier() {
    let ended = NOW - 12 * MINUTE;
    for (run, name) in [
        (dungeon("catacombs", 1, ended, &[]), "F1"),
        (dungeon("master_catacombs", 1, ended, &[]), "M1"),
        (kuudra("NONE", ended, &[]), "Basic Kuudra"),
        (kuudra("BASIC", ended, &[]), "Basic Kuudra"),
        (kuudra("HOT", ended, &[]), "Hot Kuudra"),
        (kuudra("BURNING", ended, &[]), "Burning Kuudra"),
        (kuudra("FIERY", ended, &[]), "Fiery Kuudra"),
    ] {
        assert_eq!(
            game_line(&[run]),
            format!("PolarBlunk (Apple) ran {name} alone, 12m ago")
        );
    }
}

#[test]
fn lastrun_picks_the_run_that_ended_last_in_any_order() {
    let runs = [
        dungeon("catacombs", 5, NOW - 40 * MINUTE, &[]),
        dungeon("catacombs", 7, NOW - 5 * MINUTE, &[]),
        kuudra("HOT", NOW - 20 * MINUTE, &[]),
    ];
    for order in [[0, 1, 2], [1, 2, 0], [2, 0, 1]] {
        let runs = order.map(|index| runs[index].clone());
        assert_eq!(game_line(&runs), "PolarBlunk (Apple) ran F7 alone, 5m ago");
    }
}

#[test]
fn an_old_dungeon_run_has_no_type() {
    let mut old = dungeon("catacombs", 4, NOW - 40 * MINUTE, &[ALEX]);
    old.as_object_mut().unwrap().remove("type");
    assert_eq!(
        game_line(&[old]),
        "PolarBlunk (Apple) ran F4 with Alex (Mage 50), 40m ago"
    );
}

#[test]
fn lastrun_says_when_it_does_not_know_what_the_last_run_was() {
    let ended = NOW - 5 * MINUTE;
    let with = |field: &str, value: Value| {
        let mut run = dungeon("catacombs", 7, ended, &[ALEX]);
        run[field] = value;
        run
    };
    let older = dungeon("catacombs", 4, NOW - 40 * MINUTE, &[]);
    let text = "PolarBlunk (Apple) last ran something that the bridge doesn't know";
    for unknown in [
        with("type", "RIFT".into()),
        with("dungeon_type", "crypts".into()),
        with("dungeon_tier", json!(null)),
        kuudra("ABYSSAL", ended, &[ALEX]),
    ] {
        for asks in from_both("!lastrun PolarBlunk") {
            let runs = [unknown.clone(), older.clone()];
            assert_eq!(
                shown_for(asks, with_runs(&runs)),
                (
                    format!("gc {text}, 5m ago"),
                    format!("{text}, <t:{ended}:R>")
                ),
                "{unknown}"
            );
        }
    }
    // An unknown run that is not the last one changes nothing.
    let mut unknown = dungeon("catacombs", 7, NOW - 60 * MINUTE, &[]);
    unknown["type"] = "RIFT".into();
    assert_eq!(
        game_line(&[unknown, older]),
        "PolarBlunk (Apple) ran F4 alone, 40m ago"
    );
}

#[test]
fn a_run_without_the_time_of_its_end_is_left_out() {
    let without_end = |mut run: Value| {
        run.as_object_mut().unwrap().remove("completion_ts");
        run
    };
    let known = without_end(dungeon("catacombs", 7, NOW, &[]));
    let unknown = without_end(kuudra("ABYSSAL", NOW, &[]));
    for run in [known, unknown] {
        assert_eq!(
            game_line(std::slice::from_ref(&run)),
            "No recent run found for PolarBlunk (Apple)."
        );
        let older = dungeon("catacombs", 4, NOW - 40 * MINUTE, &[]);
        assert_eq!(
            game_line(&[run, older]),
            "PolarBlunk (Apple) ran F4 alone, 40m ago"
        );
    }
}

#[test]
fn a_name_without_the_usual_shape_shows_only_the_part_before_the_colon() {
    for (name, expected) in [
        ("§6Alex§f: §eMage§b (§e50§b)", "Alex (Mage 50)"),
        ("§6Alex§f: §eMage", "Alex (Mage)"),
        ("§6Alex§f: §eMage§b [§e50§b]", "Alex"),
        ("§6Alex§f: §eMage§b (§emax§b)", "Alex"),
        ("§6Alex§f: §e50", "Alex"),
        ("§6Alex§f: §eMage: §e50", "Alex"),
        ("§6Alex§f: ", "Alex"),
        ("§6Alex", "Alex"),
    ] {
        let run = dungeon("catacombs", 7, NOW - 5 * MINUTE, &[name]);
        assert_eq!(
            game_line(&[run]),
            format!("PolarBlunk (Apple) ran F7 with {expected}, 5m ago"),
            "{name}"
        );
    }
}

#[test]
fn a_link_in_a_display_name_does_not_go_to_the_game_as_it_is() {
    let name = "§6https://example.com/a.png Alex§f: §eMage§b (§e50§b)";
    let run = dungeon("catacombs", 7, NOW - 12 * MINUTE, &[name]);
    let line = game_line(&[run]);
    assert!(
        line.starts_with("PolarBlunk (Apple) ran F7 with Alex (Mage 50), 12m ago ["),
        "{line}"
    );
    assert!(!line.contains("example.com"), "{line}");
}

#[test]
fn lastrun_says_that_it_found_no_run() {
    for member in [with_runs(&[]), json!({"dungeons": {}}), json!({})] {
        for asks in from_both("!lastrun PolarBlunk") {
            let none = "No recent run found for PolarBlunk (Apple).";
            assert_eq!(
                shown_for(asks, member.clone()),
                (format!("gc {none}"), none.into())
            );
        }
    }
}

#[test]
fn lastrun_takes_a_profile_name() {
    let with_floor = |mut profile: Value, floor| {
        let run = dungeon("catacombs", floor, 1, &[]);
        profile["members"][POLARBLUNK.as_str()]["dungeons"] = with_runs(&[run])["dungeons"].take();
        profile
    };
    let profiles = body(&[
        with_floor(selected(profile("Apple", 312)), 1),
        with_floor(profile("Pear", 400), 2),
    ]);
    for (command, start) in [
        ("!lastrun PolarBlunk", "PolarBlunk (Apple) ran F1 alone, "),
        (
            "!lastrun PolarBlunk pear",
            "PolarBlunk (Pear) ran F2 alone, ",
        ),
    ] {
        let line = game_answer(command, &profiles);
        assert!(line.starts_with(start), "{command}: {line}");
    }
}

// A dungeon has at most 5 players, and Berserk is the class with the longest name.
#[test]
fn the_longest_line_of_lastrun_fits_in_the_game() {
    let run = dungeon(
        "master_catacombs",
        7,
        NOW - 1_439 * MINUTE,
        &["§6WWWWWWWWWWWWWWWW§f: §eBerserk§b (§e50§b)"; 4],
    );
    let line = game_line(&[run]);
    let one = "WWWWWWWWWWWWWWWW (Berserk 50)";
    assert_eq!(
        line,
        format!("PolarBlunk (Apple) ran M7 with {one}, {one}, {one}, {one}, 23h 59m ago")
    );
    // The game gets "gc " in front of the line, and this name and this profile are 12 characters below the longest.
    assert!(line.len() + 12 <= 252);
}
