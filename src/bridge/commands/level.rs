use std::time::{Duration, Instant};

use super::{Definition, Invocation, Level, PLAYER, Run};
use crate::bridge::answer_style::thousands;
use crate::bridge::embeds::{Embed, GREEN, head};
use crate::bridge::lookup_answers::Lookup;
use crate::bridge::lookups::MemberProfile;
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
    core.start_lookup(
        Lookup::Level,
        player,
        invocation.caller,
        invocation.requester,
        now,
    )
}

// SkyBlock levels each need 100 experience.
const XP_PER_LEVEL: u64 = 100;

pub struct SkyBlockLevel {
    pub player: String,
    pub experience: u64,
    pub profile: String,
}

impl SkyBlockLevel {
    pub fn of(profile: &MemberProfile) -> Self {
        let experience = profile.member["leveling"]["experience"]
            .as_f64()
            .unwrap_or(0.0);
        SkyBlockLevel {
            player: profile.player.clone(),
            experience: experience as u64,
            profile: profile.profile.clone(),
        }
    }

    pub fn level(&self) -> u64 {
        self.experience / XP_PER_LEVEL
    }
}

// Pridge redraws a line in the exact shape of its level rule as a block.
pub fn level_line(level: &SkyBlockLevel) -> String {
    format!(
        "SkyBlock level for {} ({}): {} | Total XP: {} | XP for level {}: {}",
        level.player,
        level.profile,
        thousands(level.level()),
        thousands(level.experience),
        thousands(level.level() + 1),
        XP_PER_LEVEL - level.experience % XP_PER_LEVEL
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
