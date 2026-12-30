// The short names of the profile lookups.
use super::skyblock_lookups::{HYPIXEL_MEMBER_PROFILES, game_answer};

#[test]
fn a_short_name_runs_its_command() {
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
