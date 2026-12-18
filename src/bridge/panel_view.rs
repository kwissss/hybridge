use std::num::NonZeroU64;

use super::Core;
use super::answer_style::plural;
use super::commands::Level;
use super::embeds::unix;
use super::lookups::KeyState;
use super::panel::Change;
use super::panel_pages::{Area, Control};
use super::setting::{Key, SettingValue, describe};

// Discord allows 40 components in a message, and a section with its button takes 3.
pub(super) const SHOWN: usize = 8;
pub(super) const BLURPLE: u32 = 0x5865F2;
const GREY: u32 = 0x4F545C;

// A settings panel in the shape of Discord's layout components, which the adapter draws.
#[derive(Debug, Clone, PartialEq)]
pub struct Panel {
    pub color: u32,
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    // The title and status, beside the bot's avatar.
    Header {
        text: String,
        avatar: Option<String>,
    },
    Text(String),
    Divider {
        big: bool,
    },
    Section {
        text: String,
        button: PanelButton,
    },
    Buttons(Vec<PanelButton>),
    Select(Select),
}

#[derive(Debug, Clone, PartialEq)]
pub struct PanelButton {
    pub id: String,
    pub label: String,
    pub style: Style,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Style {
    Secondary,
    Success,
    Danger,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Select {
    Channel {
        id: String,
        placeholder: String,
        selected: Option<NonZeroU64>,
    },
    Roles {
        id: String,
        placeholder: String,
        selected: Vec<NonZeroU64>,
        max: u8,
    },
    Choice {
        id: String,
        placeholder: String,
        // Label and value of each option.
        options: Vec<(String, String)>,
        selected: String,
    },
}

pub fn closed(changes: &[String]) -> Panel {
    let text = if changes.is_empty() {
        "### ⚙️ Settings panel closed\nNo settings changed in it.".to_string()
    } else {
        let lines: Vec<String> = changes.iter().map(|line| format!("- {line}")).collect();
        format!(
            "### ⚙️ Settings panel closed\n{} changed in it:\n{}",
            plural(changes.len() as u64, "setting"),
            lines.join("\n")
        )
    };
    Panel {
        color: GREY,
        blocks: vec![Block::Text(format!(
            "{text}\n-# Run `/config` to open it again."
        ))],
    }
}

pub(super) fn button(
    panel: NonZeroU64,
    control: Control,
    label: &str,
    style: Style,
) -> PanelButton {
    PanelButton {
        id: control.id(panel),
        label: label.into(),
        style,
    }
}

impl Core {
    pub(super) fn panel_view(&self, panel: NonZeroU64, area: Area, level: Level) -> Panel {
        let blocks = match area {
            Area::Overview => self.overview(panel, level),
            _ => {
                let mut blocks = self.area_page(panel, area, level);
                blocks.push(Block::Divider { big: true });
                let mut row = vec![button(
                    panel,
                    Control::Area(Area::Overview),
                    "Back",
                    Style::Secondary,
                )];
                if area
                    .keys()
                    .iter()
                    .any(|&key| self.locked(key).is_none() && self.value(key).is_some())
                {
                    row.push(button(
                        panel,
                        Control::Reset(area),
                        "Reset to defaults",
                        Style::Danger,
                    ));
                }
                blocks.push(Block::Buttons(row));
                blocks
            }
        };
        Panel {
            color: BLURPLE,
            blocks,
        }
    }

    // A value for the overview, with a lock when the environment sets it.
    fn shown(&self, key: Key) -> String {
        let value = self.settings.get(key).describe();
        if self.locked(key).is_some() {
            format!("{value} 🔒")
        } else {
            value
        }
    }

    fn status(&self) -> String {
        let mut lines = Vec::new();
        lines.push(match self.settings.guild_channel {
            None => "⏸️ Not relaying: no guild chat channel is set".to_string(),
            Some(_) if !self.connections.minecraft() => {
                "⏸️ Not relaying: not connected to Hypixel".into()
            }
            Some(_) => "✅ Relaying guild chat".into(),
        });
        let Some(access) = &self.panels.access else {
            return lines.join("\n");
        };
        let channels = [
            self.settings.guild_channel,
            self.settings.officer_channel,
            self.settings.log_channel,
            self.settings.notification_channel,
        ];
        for channel in channels.into_iter().flatten() {
            if access.channels.get(&channel) == Some(&false) {
                lines.push(format!("⚠️ The bot cannot view or post in <#{channel}>"));
            }
        }
        let synced: Vec<NonZeroU64> = self.settings.managed_roles().collect();
        if !synced.is_empty() && !access.manage_roles {
            lines.push("⚠️ Role sync needs the **Manage Roles** permission".into());
        }
        for role in synced {
            if access
                .role_positions
                .get(&role)
                .is_some_and(|&position| position >= access.top_role)
            {
                lines.push(format!("⚠️ Move the bot's role above <@&{role}>"));
            }
        }
        if self.settings.sync_nicknames && !access.manage_nicknames {
            lines.push("⚠️ Nickname sync needs the **Manage Nicknames** permission".into());
        }
        lines.join("\n")
    }

    // An officer sees only the guild pages, which come after the settings.
    fn overview(&self, panel: NonZeroU64, level: Level) -> Vec<Block> {
        let edit = |area: Area| button(panel, Control::Area(area), "Edit", Style::Secondary);
        let mut blocks = vec![
            Block::Header {
                text: format!("## ⚙️ Hybridge settings\n{}", self.status()),
                avatar: self
                    .panels
                    .access
                    .as_ref()
                    .and_then(|access| access.avatar.clone()),
            },
            Block::Divider { big: true },
        ];
        if level == Level::Admin {
            blocks.extend(self.settings_sections(panel));
            blocks.push(Block::Divider { big: false });
        }
        blocks.extend([
            Block::Section {
                text: "### 📝 MOTD\nThe guild's message of the day".into(),
                button: edit(Area::Motd),
            },
            Block::Divider { big: false },
            Block::Section {
                text:
                    "### 👥 Members\nThe guild's members, when each was last seen, and their links"
                        .into(),
                button: edit(Area::Members),
            },
            Block::Divider { big: false },
            Block::Section {
                text: match self.bans.all().len() {
                    0 => "### 🚫 Bans\nNo player is banned".into(),
                    count => format!("### 🚫 Bans\n{}", plural(count as u64, "banned player")),
                },
                button: edit(Area::Bans),
            },
            Block::Divider { big: false },
            Block::Section {
                text: format!(
                    "### 🚪 Joining\nAuto-accept {} · Welcome {}",
                    self.shown(Key::AutoAccept),
                    self.shown(Key::Welcome)
                ),
                button: edit(Area::Joining),
            },
            Block::Divider { big: true },
        ]);
        if level == Level::Admin {
            blocks.push(Block::Text(self.history_text()));
        }
        blocks
    }

    fn settings_sections(&self, panel: NonZeroU64) -> Vec<Block> {
        let edit = |area: Area| button(panel, Control::Area(area), "Edit", Style::Secondary);
        let ranks = self.roster_ranks();
        let rank_count = if ranks.is_empty() {
            format!("{} set", self.settings.rank_roles.len())
        } else {
            let set = ranks
                .iter()
                .filter(|rank| {
                    self.settings
                        .rank_roles
                        .iter()
                        .any(|(name, _)| name == *rank)
                })
                .count();
            format!("{set} of {}", ranks.len())
        };
        vec![
            Block::Section {
                text: format!(
                    "### 💬 Channels\nGuild {} · Officer {}\nLog {} · Notifications {}",
                    self.shown(Key::GuildChannel),
                    self.shown(Key::OfficerChannel),
                    self.shown(Key::LogChannel),
                    self.shown(Key::NotificationChannel),
                ),
                button: edit(Area::Channels),
            },
            Block::Divider { big: false },
            Block::Section {
                text: format!(
                    "### 🛡️ Access\nOfficers {} · Admins {}",
                    self.shown(Key::OfficerRoles),
                    self.shown(Key::AdminRoles),
                ),
                button: edit(Area::Access),
            },
            Block::Divider { big: false },
            Block::Section {
                text: format!(
                    "### 🎭 Role sync\nVerified {} · Guild member {} · Ranks {rank_count}\nNicknames {} · Auto-link {}",
                    self.shown(Key::VerifiedRole),
                    self.shown(Key::GuildMemberRole),
                    self.shown(Key::SyncNicknames),
                    self.shown(Key::AutoLink),
                ),
                button: edit(Area::Roles),
            },
            Block::Divider { big: false },
            Block::Section {
                text: format!(
                    "### 📨 Relay\nPrefix {} · Links {} · Filtered {}",
                    self.shown(Key::Prefix),
                    self.shown(Key::LinkEncoder),
                    self.shown(Key::FilteredWords),
                ),
                button: edit(Area::Relay),
            },
            Block::Divider { big: false },
            Block::Section {
                text: format!(
                    "### 📣 Guild notifications\nPosting {}",
                    self.shown(Key::Notifications)
                ),
                button: edit(Area::Notifications),
            },
            Block::Divider { big: false },
            Block::Section {
                text: format!("### 🔑 Hypixel\nAPI key {}", self.key_status()),
                button: button(
                    panel,
                    Control::Area(Area::Hypixel),
                    "Details",
                    Style::Secondary,
                ),
            },
        ]
    }

    fn history_text(&self) -> String {
        if self.panels.history.is_empty() {
            return "-# **Recent changes**\n-# None yet.".into();
        }
        let lines: Vec<String> = self.panels.history.iter().map(history_line).collect();
        format!("-# **Recent changes**\n{}", lines.join("\n"))
    }

    pub(super) fn key_status(&self) -> &'static str {
        if !self.settings.lookups {
            return "not set";
        }
        match self.lookups.key {
            KeyState::Unknown => "set, checking it with Hypixel",
            KeyState::Working => "working",
            KeyState::Rejected => "rejected by Hypixel",
        }
    }
}

fn history_line(change: &Change) -> String {
    let when = unix(change.at);
    let what = match Key::from_name(&change.setting) {
        // The words stay out of the history.
        Some(key) if matches!(key.default_value(), SettingValue::Words(_)) => {
            format!("changed the {}", key.label())
        }
        Some(key) => format!(
            "set the {} to {}",
            key.label(),
            describe(key, change.new.as_deref())
        ),
        None => format!("changed {}", change.setting),
    };
    format!("-# <@{}> {what} · <t:{when}:R>", change.member)
}
