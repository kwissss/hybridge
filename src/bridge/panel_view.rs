use std::num::NonZeroU64;

use super::Core;
use super::answer_style::plural;
use super::cards::unix;
use super::commands::Level;
use super::lookups::KeyState;
use super::member_list::ListWanted;
use super::panel::Change;
use super::panel_pages::{Area, Blocks, Control, Page};
use super::setting::{Key, SettingValue, describe};

pub(super) const BLURPLE: u32 = 0x5865F2;
const GREY: u32 = 0x4F545C;
// The closed panel's button. It names no panel, so it still opens one after a restart.
pub(super) const REOPEN: &str = "cfg:reopen";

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

pub(super) static OVERVIEW: Page = Page {
    // The setup checklist names the guild from the member list.
    opened: |core, _, _| {
        core.want_member_list(ListWanted::Any);
        Vec::new()
    },
    ..Page::new(
        "overview",
        Level::Officer,
        Blocks::Own(|core, panel, level| core.overview(panel, level)),
    )
};

pub fn closed(changes: &[String]) -> Panel {
    let text = if changes.is_empty() {
        "### ⚙️ Settings panel closed\nNothing changed.".to_string()
    } else {
        let lines: Vec<String> = changes.iter().map(|line| format!("- {line}")).collect();
        format!(
            "### ⚙️ Settings panel closed\n{} changed:\n{}",
            plural(changes.len() as u64, "setting"),
            lines.join("\n")
        )
    };
    Panel {
        color: GREY,
        blocks: vec![
            Block::Text(text),
            Block::Buttons(vec![PanelButton {
                id: REOPEN.into(),
                label: "Open again".into(),
                style: Style::Secondary,
            }]),
        ],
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

// A button of the page's own controls.
pub(super) fn page_button(
    panel: NonZeroU64,
    area: Area,
    action: &str,
    label: &str,
    style: Style,
) -> PanelButton {
    button(panel, Control::Page(area, action.into()), label, style)
}

impl Core {
    pub(super) fn panel_view(&self, panel: NonZeroU64, area: Area, level: Level) -> Panel {
        let mut blocks = match area.page().blocks {
            Blocks::Settings(heading) => {
                let mut blocks = vec![Block::Text(heading.into()), Block::Divider { big: false }];
                blocks.extend(self.setting_fields(panel, area));
                blocks
            }
            Blocks::Topic(heading) => {
                let mut blocks = vec![Block::Text(heading.into()), Block::Divider { big: false }];
                blocks.extend(self.sub_page_sections(panel, area, level));
                blocks
            }
            Blocks::Own(blocks) => blocks(self, panel, level),
        };
        // The overview is the panel's home, with no way back.
        if area != Area::Overview {
            blocks.push(Block::Divider { big: true });
            blocks.extend(self.bottom_row(panel, area));
        }
        Panel {
            color: BLURPLE,
            blocks,
        }
    }

    // Back, and Reset to defaults while the page has a changed setting, or the question of a
    // pressed Reset to defaults.
    fn bottom_row(&self, panel: NonZeroU64, area: Area) -> Vec<Block> {
        if self.panels.asks_reset(panel) {
            return vec![
                Block::Text("Reset all settings on this page?".into()),
                Block::Buttons(vec![
                    button(panel, Control::ConfirmReset(area), "Reset", Style::Danger),
                    button(
                        panel,
                        Control::CancelReset(area),
                        "Cancel",
                        Style::Secondary,
                    ),
                ]),
            ];
        }
        let mut row = vec![button(
            panel,
            Control::Area(area.parent()),
            "Back",
            Style::Secondary,
        )];
        if area.keys().iter().any(|&key| {
            self.settings.locked(key).is_none() && key.stored(&self.settings.get(key)).is_some()
        }) {
            row.push(button(
                panel,
                Control::Reset(area),
                "Reset to defaults",
                Style::Danger,
            ));
        }
        vec![Block::Buttons(row)]
    }

    // A value for a page's section, with a lock when the environment sets it.
    pub(super) fn shown(&self, key: Key) -> String {
        let value = self.settings.get(key).describe();
        if self.settings.locked(key).is_some() {
            format!("{value} 🔒")
        } else {
            value
        }
    }

    fn status(&self, level: Level) -> String {
        let mut lines = self.setup_checklist(level);
        if lines.is_empty() {
            lines.push(
                self.not_relaying()
                    .unwrap_or("✅ Relaying guild chat")
                    .into(),
            );
        }
        lines.extend(self.warnings());
        lines.join("\n")
    }

    pub(super) fn not_relaying(&self) -> Option<&'static str> {
        match self.settings.guild_channel() {
            None => Some("⏸️ Not relaying: no guild chat channel is set"),
            Some(_) if !self.connections.minecraft() => {
                Some("⏸️ Not relaying: not connected to Hypixel")
            }
            Some(_) => None,
        }
    }

    // What the bot lacks on Discord for the settings.
    pub(super) fn warnings(&self) -> Vec<String> {
        let mut lines = Vec::new();
        let Some(access) = &self.panels.access else {
            return lines;
        };
        let channels = [
            self.settings.guild_channel(),
            self.settings.officer_channel(),
            self.settings.log_channel(),
            self.settings.notification_channel(),
        ];
        for channel in channels.into_iter().flatten() {
            if access.channels.get(&channel) == Some(&false) {
                lines.push(format!("⚠️ The bot cannot view or post in <#{channel}>"));
            }
        }
        let synced: Vec<NonZeroU64> = self
            .settings
            .managed_roles()
            .chain(self.settings.join_roles().iter().copied())
            .collect();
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
        if self.settings.sync_nicknames() && !access.manage_nicknames {
            lines.push("⚠️ Nickname sync needs the **Manage Nicknames** permission".into());
        }
        lines
    }

    // The status, then a section for each topic that the member can open.
    fn overview(&self, panel: NonZeroU64, level: Level) -> Vec<Block> {
        let mut blocks = vec![
            Block::Header {
                text: format!("## ⚙️ Hybridge settings\n{}", self.status(level)),
                avatar: self
                    .panels
                    .access
                    .as_ref()
                    .and_then(|access| access.avatar.clone()),
            },
            Block::Divider { big: true },
        ];
        blocks.extend(self.sub_page_sections(panel, Area::Overview, level));
        blocks.push(Block::Divider { big: true });
        if level == Level::Admin {
            blocks.push(Block::Text(self.history_text()));
        }
        blocks
    }

    fn history_text(&self) -> String {
        if self.panels.history.is_empty() {
            return "-# **Recent changes**\n-# None yet.".into();
        }
        let lines: Vec<String> = self.panels.history.iter().map(history_line).collect();
        format!("-# **Recent changes**\n{}", lines.join("\n"))
    }

    pub(super) fn key_status(&self) -> &'static str {
        if !self.settings.lookups() {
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
