// The short names of the commands.
use serde_json::json;

use super::answer_ages::polarblunk_profiles;
use super::skyblock_lookups::game_answer;
use super::*;

#[test]
fn a_short_name_runs_its_lookup() {
    let profiles = polarblunk_profiles(json!({"currencies": {"essence": {}}}));
    for (short, expected) in [
        (
            "nuc",
            "No Crystal Nucleus runs found for PolarBlunk (Apple).",
        ),
        ("profile", "PolarBlunk has Apple 0 (selected)"),
        ("lr", "No recent run found for PolarBlunk (Apple)."),
        ("fish", "No catches found for PolarBlunk (Apple)."),
        ("death", "No deaths found for PolarBlunk (Apple)."),
        ("minion", "No minions found for PolarBlunk (Apple)."),
        ("corpse", "No corpses found for PolarBlunk (Apple)."),
        ("fossil", "No fossils found for PolarBlunk (Apple)."),
        ("ore", "No ores found for PolarBlunk (Apple)."),
        ("ess", "PolarBlunk (Apple) has no essence."),
    ] {
        let answer = game_answer(&format!("!{short} PolarBlunk"), &profiles);
        assert_eq!(answer, expected, "{short}");
    }
}

// The answers of these need no request to Hypixel.
#[test]
fn a_short_name_runs_its_command() {
    for (command, expected) in [
        ("nr", "Officers give the ranks in this guild."),
        (
            "event",
            "Jacob's Contest in 1m 38s, Dark Auction in 41m 38s, Cult of the Fallen Star in 1h 41m",
        ),
    ] {
        let (mut core, now) = ready_core_with(knows_steve());
        let asks = line(&format!("Guild > [VIP] Steve [Member]: !{command}"));
        let mut actions = core.handle(asks, now);
        actions.extend(core.handle(Event::Tick, now + Duration::from_secs(1)));
        let mut sent = sends(actions);
        sent.retain(|action| matches!(action, Action::SendInGame(_)));
        assert_eq!(sent, [gc(expected)], "{command}");
    }
}
