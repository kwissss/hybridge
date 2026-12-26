use super::{Argument, CORRECTION_COOLDOWN, Category, Definition, Kind, Level, Run, Switch};
use crate::bridge::{Key, Settings};

const COMPETITION: Definition = Definition {
    name: "competition",
    aliases: &["comp"],
    title: "Competition",
    description: "Show the standings of the guild competition, or sign up",
    category: Some(Category::Guild),
    game_help: None,
    level: Level::Everyone,
    cooldown: CORRECTION_COOLDOWN,
    arguments: &[Argument {
        name: "action",
        description: "join to sign up, or leave to sign off. Empty for the standings",
        max_length: 5,
        required: false,
        kind: Kind::Choice(&["join", "leave"]),
    }],
    run: Run::Answer(|core, invocation, now| core.competition_command(invocation, now)),
    limit: None,
    approval: None,
    link_hint: false,
    always_in_game: false,
    grantable: false,
    prefix_names: &[],
    second_words: &[],
    switch: Some(Switch {
        key: Key::ColeweightLeaderboards,
        is_on: Settings::leaderboards,
    }),
};

pub(super) const COMMANDS: &[Definition] = &[COMPETITION];
