use std::num::NonZeroU64;

use super::answer_style::plural;
use super::cards::{YELLOW, escaped, unix};
use super::commands::Level;
use super::lookups::KeyState;
use super::member_list::ListWanted;
use super::panel::Change;
use super::panel_pages::{Area, Blocks, Control, Page};
use super::setting::{Key, SettingValue, describe};
use super::{Chat, Core};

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
        "### Settings panel closed\nNothing changed.".to_string()
    } else {
        let lines: Vec<String> = changes.iter().map(|line| format!("- {line}")).collect();
        format!(
            "### Settings panel closed\n{} changed:\n{}",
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
        let attention = if area == Area::Overview {
            self.not_relaying().is_some() || !self.problems().is_empty()
        } else {
            let disabled = self.disabled_blocks(panel, area);
            let attention = !disabled.is_empty();
            blocks.extend(disabled);
            blocks.push(Block::Divider { big: true });
            blocks.extend(self.bottom_row(panel, area));
            attention
        };
        Panel {
            color: if attention { YELLOW } else { BLURPLE },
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

    // The Hypixel connection and the relay, one line each.
    pub(super) fn status_lines(&self) -> String {
        let hypixel = match (self.connections.minecraft(), self.bridge_account.name()) {
            (true, Some(name)) => format!("🟢 Hypixel: {}", escaped(name)),
            (true, None) => "🟢 Connected to Hypixel".into(),
            (false, _) => "🔴 Not connected to Hypixel".into(),
        };
        let relay = match (self.not_relaying(), self.settings.guild_channel()) {
            (None, Some(channel)) => format!("🟢 Guild chat ↔ <#{channel}>"),
            (reason, _) => format!("🔴 {}", reason.unwrap_or_default()),
        };
        format!("{hypixel}\n{relay}")
    }

    // The problems under their heading, or nothing without a problem.
    pub(super) fn needs_attention(&self) -> Option<String> {
        let problems = self.problems();
        (!problems.is_empty()).then(|| format!("**⚠️ NEEDS ATTENTION**\n{}", problems.join("\n")))
    }

    pub(super) fn not_relaying(&self) -> Option<&'static str> {
        match self.settings.guild_channel() {
            None => Some("Guild chat is off: no guild channel is set"),
            Some(_) if !self.connections.minecraft() => {
                Some("Guild chat is off: not connected to Hypixel")
            }
            Some(_) if self.bridge_channel(Chat::Guild).is_none() => Some("Guild chat is off"),
            Some(_) => None,
        }
    }

    // The disabled features, the ladder ranks out of the rank reach, and the roles above the
    // bot's.
    pub(super) fn problems(&self) -> Vec<String> {
        let mut lines = self.disabled_lines();
        if self.settings.auto_ranks() {
            lines.extend(self.out_of_reach(&self.auto_ranks.rules));
        }
        let Some(access) = &self.panels.access else {
            return lines;
        };
        let synced: Vec<NonZeroU64> = self
            .settings
            .managed_roles()
            .chain(self.settings.join_roles().iter().copied())
            .collect();
        for role in synced {
            if access
                .role_positions
                .get(&role)
                .is_some_and(|&position| position >= access.top_role)
            {
                lines.push(format!("Move the bot's role above <@&{role}>."));
            }
        }
        lines
    }

    // The status, then a section for each topic that the member can open.
    fn overview(&self, panel: NonZeroU64, level: Level) -> Vec<Block> {
        let checklist = self.setup_checklist(level);
        let status = if checklist.is_empty() {
            self.status_lines()
        } else {
            checklist.join("\n")
        };
        let mut blocks = vec![
            Block::Header {
                text: "## Hybridge settings".into(),
                avatar: self
                    .panels
                    .access
                    .as_ref()
                    .and_then(|access| access.avatar.clone()),
            },
            Block::Divider { big: false },
            Block::Text(status),
            Block::Divider { big: false },
        ];
        if let Some(problems) = self.needs_attention() {
            blocks.extend([Block::Text(problems), Block::Divider { big: false }]);
        }
        blocks.extend(self.sub_page_sections(panel, Area::Overview, level));
        blocks.push(Block::Divider { big: true });
        if level == Level::Admin
            && let Some(change) = self.panels.history.first()
        {
            blocks.push(Block::Text(format!(
                "-# Last change by <@{}> · <t:{}:R>",
                change.member,
                unix(change.at)
            )));
        }
        blocks
    }

    pub(super) fn history_text(&self) -> String {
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
