// The short names of the commands.
use super::skyblock_lookups::{HYPIXEL_MEMBER_PROFILES, game_answer};
use super::*;

#[test]
fn a_short_name_runs_its_lookup() {
    for (short, name) in [
        ("nuc", "nucleus"),
        ("profile", "profiles"),
        ("lr", "lastrun"),
        ("fish", "fishing"),
        ("death", "deaths"),
        ("minion", "minions"),
        ("corpse", "corpses"),
        ("fossil", "fossils"),
        ("ore", "ores"),
        ("ess", "essence"),
    ] {
        let answer =
            |command| game_answer(&format!("!{command} PolarBlunk"), HYPIXEL_MEMBER_PROFILES);
        assert_eq!(answer(short), answer(name), "{short}");
    }
}

// The answers of these need no request to Hypixel.
#[test]
fn a_short_name_runs_its_command() {
    let all_on = settings()
        .with_coleweight(true)
        .with_coleweight_leaderboards(true);
    let answers = |command: &str| {
        let (mut core, now) = ready_core_with((all_on.clone(), knows_steve()));
        let asks = line(&format!("Guild > [VIP] Steve [Member]: !{command}"));
        let mut actions = core.handle(asks, now);
        actions.extend(core.handle(Event::Tick, now + Duration::from_secs(1)));
        let mut sent = sends(actions);
        sent.retain(|action| matches!(action, Action::SendInGame(_)));
        assert_eq!(sent.len(), 1, "{command}: {sent:?}");
        sent
    };
    for (short, name) in [
        ("cwtop", "coleweighttop"),
        ("cwtop month", "coleweighttop month"),
        ("nr", "nextrank"),
        ("event", "events"),
    ] {
        assert_eq!(answers(short), answers(name), "{short}");
    }
}
