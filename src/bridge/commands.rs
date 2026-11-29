use std::time::Duration;

use super::embeds::{Embed, GREEN, RED, head};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Command {
    Level,
    Online,
    Status,
    Settings,
    Reconnect,
}

// Higher levels can use everything that lower levels can.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Everyone,
    Officer,
    Operator,
}

impl Level {
    pub fn members(self) -> &'static str {
        match self {
            Level::Everyone => "members",
            Level::Officer => "officers",
            Level::Operator => "operators",
        }
    }
}

pub struct Definition {
    pub name: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub command: Command,
    pub level: Level,
    pub cooldown: Duration,
    // A slash command requires its argument.
    pub argument: Option<(&'static str, &'static str)>,
}

pub const LEVEL: Definition = Definition {
    name: "level",
    title: "SkyBlock Level",
    description: "Show a player's SkyBlock level",
    command: Command::Level,
    level: Level::Everyone,
    cooldown: Duration::from_secs(10),
    argument: Some(("player", "The Minecraft name of the player")),
};

pub const ONLINE: Definition = Definition {
    name: "online",
    title: "Online Members",
    description: "List the guild members who are online",
    command: Command::Online,
    level: Level::Everyone,
    cooldown: Duration::from_secs(10),
    argument: None,
};

pub const STATUS: Definition = Definition {
    name: "status",
    title: "Status",
    description: "Show whether the bridge is connected to Hypixel and Discord",
    command: Command::Status,
    level: Level::Everyone,
    cooldown: Duration::from_secs(10),
    argument: None,
};

pub const SETTINGS: Definition = Definition {
    name: "settings",
    title: "Settings",
    description: "Show each effective setting and its source",
    command: Command::Settings,
    level: Level::Operator,
    cooldown: Duration::from_secs(10),
    argument: None,
};

pub const RECONNECT: Definition = Definition {
    name: "reconnect",
    title: "Reconnect",
    description: "Start a new Minecraft session",
    command: Command::Reconnect,
    level: Level::Operator,
    cooldown: Duration::from_secs(10),
    argument: None,
};

pub const DEFINITIONS: [Definition; 5] = [LEVEL, ONLINE, STATUS, SETTINGS, RECONNECT];

pub fn cooldown(command: Command) -> Duration {
    DEFINITIONS
        .iter()
        .find(|definition| definition.command == command)
        .map_or(Duration::ZERO, |definition| definition.cooldown)
}

pub fn find(name: &str) -> Option<&'static Definition> {
    DEFINITIONS
        .iter()
        .find(|definition| definition.name.eq_ignore_ascii_case(name))
}

#[derive(Debug, Default)]
pub struct OnlineList {
    pub groups: Vec<(String, Vec<String>)>,
    pub online: u32,
    pub total: u32,
}

fn state(up: bool) -> &'static str {
    if up { "connected" } else { "disconnected" }
}

pub fn status_line(minecraft: bool, discord: bool, uptime: Duration) -> String {
    format!(
        "Hypixel {}, Discord {}, up {}",
        state(minecraft),
        state(discord),
        hours_minutes_seconds(uptime)
    )
}

fn hours_minutes_seconds(duration: Duration) -> String {
    let seconds = duration.as_secs();
    format!(
        "{}h {}m {}s",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60
    )
}

pub fn status_embed(minecraft: bool, discord: bool, uptime: Duration, queued: usize) -> Embed {
    let mut description = format!(
        "Hypixel: {}\nDiscord: {}\nUptime: {}",
        state(minecraft),
        state(discord),
        hours_minutes_seconds(uptime)
    );
    if queued > 0 {
        description.push_str(&format!("\nSend queue: {queued}"));
    }
    Embed {
        author: Some(STATUS.title.into()),
        icon_url: None,
        color: if minecraft && discord { GREEN } else { RED },
        description,
        fields: Vec::new(),
    }
}

// Names that do not fit in `room` bytes become a count, so the reply stays one line.
pub fn online_line(list: &OnlineList, room: usize) -> String {
    let names: Vec<&str> = list
        .groups
        .iter()
        .flat_map(|(_, members)| members)
        .map(|member| member.rsplit(' ').next().unwrap_or(member))
        .collect();
    let mut line = format!("Online {}/{}:", list.online, list.total);
    for (shown, name) in names.iter().enumerate() {
        let separator = if shown == 0 { " " } else { ", " };
        let rest = names.len() - shown - 1;
        let more = if rest == 0 {
            0
        } else {
            format!(" and {rest} more").len()
        };
        if line.len() + separator.len() + name.len() + more > room {
            line.push_str(&format!(" and {} more", names.len() - shown));
            return line;
        }
        line.push_str(separator);
        line.push_str(name);
    }
    line
}

pub fn online_embed(list: &OnlineList) -> Embed {
    let groups: Vec<String> = list
        .groups
        .iter()
        .map(|(rank, members)| {
            let members: Vec<String> = members.iter().map(|member| format!("`{member}`")).collect();
            format!("**{rank}**: {}", members.join(", "))
        })
        .collect();
    Embed {
        author: Some(format!("Online Members: {} of {}", list.online, list.total)),
        icon_url: None,
        color: GREEN,
        description: groups.join("\n"),
        fields: Vec::new(),
    }
}

// Discord allows at most this many characters in a field value.
const FIELD_VALUE_LIMIT: usize = 1024;

pub fn settings_embed(rows: &[(String, String, String)]) -> Embed {
    let fields = rows
        .iter()
        .map(|(key, value, source)| {
            // Code spans keep Markdown from eating the underscores in variable names.
            let mut field = format!("`{value}`\n`{source}`");
            if field.chars().count() > FIELD_VALUE_LIMIT {
                field = field
                    .chars()
                    .take(FIELD_VALUE_LIMIT - 2)
                    .collect::<String>()
                    + "…`";
            }
            (key.clone(), field)
        })
        .collect();
    Embed {
        author: Some(SETTINGS.title.into()),
        icon_url: None,
        color: GREEN,
        description: String::new(),
        fields,
    }
}

// While Hypixel is down, the bridge already reconnects by itself.
pub fn reconnect_embed(connected: bool) -> Embed {
    Embed {
        author: Some(RECONNECT.title.into()),
        icon_url: None,
        color: GREEN,
        description: if connected {
            "Reconnecting to Hypixel."
        } else {
            "The bridge is already reconnecting to Hypixel."
        }
        .into(),
        fields: Vec::new(),
    }
}

pub fn failure_embed(title: &str, text: &str) -> Embed {
    Embed {
        author: Some(title.into()),
        icon_url: None,
        color: RED,
        description: text.into(),
        fields: Vec::new(),
    }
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
