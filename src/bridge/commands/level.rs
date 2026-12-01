use std::time::{Duration, Instant};

use super::{Definition, Invocation, Level, PLAYER, Run};
use crate::bridge::embeds::{Embed, GREEN, head};
use crate::bridge::{Action, Core};

pub const LEVEL: Definition = Definition {
    name: "level",
    title: "SkyBlock Level",
    description: "Show a player's SkyBlock level",
    level: Level::Everyone,
    cooldown: Duration::from_secs(10),
    arguments: &[PLAYER],
    run: Run::Answer(level),
};

pub(super) const COMMANDS: &[Definition] = &[LEVEL];

fn level(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let player = invocation.arguments.first().cloned();
    core.start_level(player, invocation.caller, invocation.requester, now)
}

// SkyBlock levels each need 100 experience.
const XP_PER_LEVEL: u64 = 100;

pub struct SkyBlockLevel {
    pub player: String,
    pub experience: u64,
    pub profile: String,
}

impl SkyBlockLevel {
    fn level(&self) -> u64 {
        self.experience / XP_PER_LEVEL
    }
}

// A colon would make mods that parse bridge lines read the line as a Discord message.
pub fn level_line(level: &SkyBlockLevel) -> String {
    let progress = level.experience % XP_PER_LEVEL;
    format!(
        "SkyBlock level for {} ({}) is {}.{progress:02} | {} XP to level {}",
        level.player,
        level.profile,
        level.level(),
        XP_PER_LEVEL - progress,
        level.level() + 1
    )
}

pub fn level_embed(level: &SkyBlockLevel) -> Embed {
    Embed {
        author: Some(level.player.clone()),
        icon_url: Some(head(&level.player)),
        color: GREEN,
        description: String::new(),
        fields: vec![
            ("SkyBlock Level".into(), level.level().to_string()),
            (
                "Progress".into(),
                format!("{}/{XP_PER_LEVEL} XP", level.experience % XP_PER_LEVEL),
            ),
            ("Profile".into(), level.profile.clone()),
        ],
    }
}
