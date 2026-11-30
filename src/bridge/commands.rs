use std::num::NonZeroU64;
use std::time::Duration;

use super::embeds::{Embed, GREEN, RED, YELLOW, head};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Command {
    Level,
    Online,
    Status,
    Settings,
    Reconnect,
    Logout,
    Mute,
    Unmute,
    Invite,
    Kick,
    Promote,
    Demote,
    SetRank,
    Accept,
    Leave,
    Join,
    GuildInfo,
    Quest,
    Top,
    Member,
    History,
    Log,
    MotdPreview,
    MotdList,
    MotdAdd,
    MotdSet,
    MotdClear,
    Slow,
    Link,
    Unlink,
}

// How a command runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    // The core answers from what it knows.
    Member,
    // The bridge account runs a guild command, and the reply goes into an audit entry.
    GuildCommand,
    // The bridge account runs a guild command that only shows something, and the member sees
    // Hypixel's output.
    Query,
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
    // A slash command requires all its arguments.
    pub arguments: &'static [Argument],
    pub kind: Kind,
}

pub struct Argument {
    pub name: &'static str,
    pub description: &'static str,
    pub max_length: u16,
    // A missing optional argument comes as an empty text.
    pub required: bool,
    // A yes or no choice, which comes as "true" or "false".
    pub flag: bool,
}

// Minecraft names have at most 16 characters.
const PLAYER: Argument = Argument {
    name: "player",
    description: "The Minecraft name of the player",
    max_length: 16,
    required: true,
    flag: false,
};

// Hypixel reads everyone as the whole guild chat.
const PLAYER_OR_EVERYONE: Argument = Argument {
    name: "player",
    description: "The Minecraft name of the player, or everyone for the whole guild chat",
    max_length: 16,
    required: true,
    flag: false,
};

pub const LEVEL: Definition = Definition {
    name: "level",
    title: "SkyBlock Level",
    description: "Show a player's SkyBlock level",
    command: Command::Level,
    level: Level::Everyone,
    cooldown: Duration::from_secs(10),
    arguments: &[PLAYER],
    kind: Kind::Member,
};

pub const ONLINE: Definition = Definition {
    name: "online",
    title: "Online Members",
    description: "List the guild members who are online",
    command: Command::Online,
    level: Level::Everyone,
    cooldown: Duration::from_secs(10),
    arguments: &[
        Argument {
            name: "rank",
            description: "Only members with this guild rank",
            max_length: 32,
            required: false,
            flag: false,
        },
        Argument {
            name: "count",
            description: "Only the number of online members",
            max_length: 5,
            required: false,
            flag: true,
        },
    ],
    kind: Kind::Member,
};

pub const STATUS: Definition = Definition {
    name: "status",
    title: "Status",
    description: "Show whether the bridge is connected to Hypixel and Discord",
    command: Command::Status,
    level: Level::Everyone,
    cooldown: Duration::from_secs(10),
    arguments: &[],
    kind: Kind::Member,
};

pub const SETTINGS: Definition = Definition {
    name: "settings",
    title: "Settings",
    description: "Show each effective setting and its source",
    command: Command::Settings,
    level: Level::Operator,
    cooldown: Duration::from_secs(10),
    arguments: &[],
    kind: Kind::Member,
};

pub const RECONNECT: Definition = Definition {
    name: "reconnect",
    title: "Reconnect",
    description: "Start a new Minecraft session",
    command: Command::Reconnect,
    level: Level::Operator,
    cooldown: Duration::from_secs(10),
    arguments: &[],
    kind: Kind::Member,
};

// Like a moderation command, a logout asks for a typed name first and leaves an audit entry.
pub const LOGOUT: Definition = Definition {
    name: "logout",
    title: "Log out",
    description: "Log the bridge account out and start a new Microsoft login",
    command: Command::Logout,
    level: Level::Operator,
    cooldown: Duration::ZERO,
    arguments: &[],
    kind: Kind::GuildCommand,
};

const fn moderation(
    name: &'static str,
    title: &'static str,
    description: &'static str,
    command: Command,
    arguments: &'static [Argument],
) -> Definition {
    Definition {
        name,
        title,
        description,
        command,
        level: Level::Officer,
        cooldown: Duration::ZERO,
        arguments,
        kind: Kind::GuildCommand,
    }
}

pub const MUTE: Definition = moderation(
    "mute",
    "Mute",
    "Mute a guild member in guild chat",
    Command::Mute,
    &[
        PLAYER_OR_EVERYONE,
        Argument {
            name: "duration",
            description: "How long, for example 30m, 12h, or 7d",
            max_length: 8,
            required: true,
            flag: false,
        },
    ],
);

pub const UNMUTE: Definition = moderation(
    "unmute",
    "Unmute",
    "Unmute a guild member",
    Command::Unmute,
    &[PLAYER_OR_EVERYONE],
);

pub const INVITE: Definition = moderation(
    "invite",
    "Invite",
    "Invite a player to the guild",
    Command::Invite,
    &[PLAYER],
);

pub const KICK: Definition = moderation(
    "kick",
    "Kick",
    "Kick a member from the guild",
    Command::Kick,
    &[
        PLAYER,
        Argument {
            name: "reason",
            description: "Why the member is kicked",
            max_length: 100,
            required: true,
            flag: false,
        },
    ],
);

pub const PROMOTE: Definition = moderation(
    "promote",
    "Promote",
    "Promote a guild member by one rank",
    Command::Promote,
    &[PLAYER],
);

pub const DEMOTE: Definition = moderation(
    "demote",
    "Demote",
    "Demote a guild member by one rank",
    Command::Demote,
    &[PLAYER],
);

pub const SETRANK: Definition = moderation(
    "setrank",
    "Set Rank",
    "Give a guild member a guild rank",
    Command::SetRank,
    &[
        PLAYER,
        Argument {
            name: "rank",
            description: "The name of the guild rank",
            max_length: 32,
            required: true,
            flag: false,
        },
    ],
);

pub const ACCEPT: Definition = moderation(
    "accept",
    "Accept",
    "Accept a player's request to join the guild",
    Command::Accept,
    &[PLAYER],
);

pub const LEAVE: Definition = Definition {
    level: Level::Operator,
    ..moderation(
        "leave",
        "Leave",
        "Make the bridge account leave its guild",
        Command::Leave,
        &[],
    )
};

pub const JOIN: Definition = Definition {
    level: Level::Operator,
    ..moderation(
        "join",
        "Join",
        "Make the bridge account ask to join a guild",
        Command::Join,
        &[Argument {
            name: "guild",
            description: "The name of the guild",
            max_length: 32,
            required: true,
            flag: false,
        }],
    )
};

const fn query(
    name: &'static str,
    title: &'static str,
    description: &'static str,
    command: Command,
    level: Level,
) -> Definition {
    Definition {
        name,
        title,
        description,
        command,
        level,
        cooldown: Duration::from_secs(10),
        arguments: &[],
        kind: Kind::Query,
    }
}

pub const GUILD_INFO: Definition = query(
    "guildinfo",
    "Guild Info",
    "Show the guild's level, experience, and members",
    Command::GuildInfo,
    Level::Everyone,
);

pub const QUEST: Definition = query(
    "quest",
    "Guild Quest",
    "Show the progress of this week's guild quest",
    Command::Quest,
    Level::Everyone,
);

pub const TOP: Definition = query(
    "top",
    "Top Members",
    "List the members with the most guild experience today",
    Command::Top,
    Level::Everyone,
);

pub const MEMBER: Definition = Definition {
    arguments: &[PLAYER],
    ..query(
        "member",
        "Guild Member",
        "Show a guild member's rank, join date, and guild experience",
        Command::Member,
        Level::Everyone,
    )
};

pub const HISTORY: Definition = query(
    "history",
    "Guild History",
    "Show the guild events of the last 24 hours",
    Command::History,
    Level::Officer,
);

pub const LOG: Definition = query(
    "log",
    "Guild Log",
    "Show the guild's audit log",
    Command::Log,
    Level::Officer,
);

// A name with a space is a subcommand on Discord.
pub const MOTD_PREVIEW: Definition = query(
    "motd preview",
    "MOTD",
    "Show the MOTD as players see it",
    Command::MotdPreview,
    Level::Officer,
);

pub const MOTD_LIST: Definition = query(
    "motd list",
    "MOTD",
    "List the lines of the MOTD",
    Command::MotdList,
    Level::Officer,
);

const MOTD_TEXT: Argument = Argument {
    name: "text",
    description: "The text of the line",
    max_length: 100,
    required: true,
    flag: false,
};

pub const MOTD_ADD: Definition = moderation(
    "motd add",
    "MOTD",
    "Add a line to the MOTD",
    Command::MotdAdd,
    &[MOTD_TEXT],
);

pub const MOTD_SET: Definition = moderation(
    "motd set",
    "MOTD",
    "Replace a line of the MOTD",
    Command::MotdSet,
    &[
        Argument {
            name: "line",
            description: "The number of the line, as /motd list shows it",
            max_length: 2,
            required: true,
            flag: false,
        },
        MOTD_TEXT,
    ],
);

pub const MOTD_CLEAR: Definition = moderation(
    "motd clear",
    "MOTD",
    "Clear the MOTD",
    Command::MotdClear,
    &[],
);

pub const SLOW: Definition = moderation(
    "slow",
    "Slow Chat",
    "Turn slow chat on or off, so members wait 10 seconds between messages",
    Command::Slow,
    &[],
);

const OPTIONAL_PLAYER: Argument = Argument {
    required: false,
    ..PLAYER
};

pub const LINK: Definition = Definition {
    name: "link",
    title: "Link",
    description: "Link your Discord account to your Minecraft account",
    command: Command::Link,
    level: Level::Everyone,
    cooldown: Duration::from_secs(10),
    arguments: &[OPTIONAL_PLAYER],
    kind: Kind::Member,
};

pub const UNLINK: Definition = Definition {
    name: "unlink",
    title: "Unlink",
    description: "Remove your link, or as an operator a player's link",
    command: Command::Unlink,
    level: Level::Everyone,
    cooldown: Duration::ZERO,
    arguments: &[OPTIONAL_PLAYER],
    kind: Kind::Member,
};

pub const DEFINITIONS: [Definition; 30] = [
    LEVEL,
    ONLINE,
    STATUS,
    SETTINGS,
    RECONNECT,
    LOGOUT,
    MUTE,
    UNMUTE,
    INVITE,
    KICK,
    PROMOTE,
    DEMOTE,
    SETRANK,
    ACCEPT,
    LEAVE,
    JOIN,
    GUILD_INFO,
    QUEST,
    TOP,
    MEMBER,
    HISTORY,
    LOG,
    MOTD_PREVIEW,
    MOTD_LIST,
    MOTD_ADD,
    MOTD_SET,
    MOTD_CLEAR,
    SLOW,
    LINK,
    UNLINK,
];

pub fn cooldown(command: Command) -> Duration {
    DEFINITIONS
        .iter()
        .find(|definition| definition.command == command)
        .map_or(Duration::ZERO, |definition| definition.cooldown)
}

// The command as the member wrote it, for an audit entry.
pub fn written(definition: &Definition, arguments: &[String]) -> String {
    std::iter::once(format!("/{}", definition.name))
        .chain(arguments.iter().cloned())
        .collect::<Vec<_>>()
        .join(" ")
}

// Only such a name goes into a URL or a guild command.
pub fn valid_player_name(name: &str) -> bool {
    (1..=16).contains(&name.len())
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

pub fn find(name: &str) -> Option<&'static Definition> {
    DEFINITIONS
        .iter()
        .find(|definition| definition.name.eq_ignore_ascii_case(name))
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
    result_embed(title, text, RED)
}

pub fn result_embed(title: &str, text: &str, color: u32) -> Embed {
    Embed {
        author: Some(title.into()),
        icon_url: None,
        color,
        description: text.into(),
        fields: Vec::new(),
    }
}

pub fn join_request_embed(player: &str) -> Embed {
    Embed {
        author: Some(format!("{player} wants to join the guild")),
        icon_url: Some(head(player)),
        color: YELLOW,
        description: String::new(),
        fields: Vec::new(),
    }
}

pub fn audit_embed(
    title: &str,
    member: NonZeroU64,
    command: &str,
    reply: &str,
    color: u32,
) -> Embed {
    Embed {
        fields: vec![
            ("Member".into(), format!("<@{member}>")),
            ("Command".into(), command.into()),
            ("Reply".into(), reply.into()),
        ],
        ..result_embed(title, "", color)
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
