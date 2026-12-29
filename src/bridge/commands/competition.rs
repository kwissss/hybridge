use super::{Argument, CORRECTION_COOLDOWN, Category, Definition, Kind, Level, Run, Switch};
use crate::bridge::{Key, Settings};

pub const COMPETITION: Definition = Definition {
    aliases: &["comp"],
    category: Some(Category::Guild),
    arguments: &[Argument {
        name: "action",
        description: "join to sign up, or leave to sign off. Empty for the standings",
        max_length: 5,
        required: false,
        kind: Kind::Choice(&["join", "leave"]),
    }],
    switch: Some(Switch {
        key: Key::ColeweightLeaderboards,
        is_on: Settings::leaderboards,
    }),
    ..Definition::new(
        "competition",
        "Competition",
        "Show the standings of the guild competition, or sign up",
        Level::Everyone,
        CORRECTION_COOLDOWN,
        Run::Answer(|core, invocation, now| core.competition_command(invocation, now)),
    )
};
