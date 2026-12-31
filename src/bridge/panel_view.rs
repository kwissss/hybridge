use std::num::NonZeroU64;

use super::answer_style::plural;
use super::bot_reach::SyncedRole;
use super::cards::{YELLOW, unix};
use super::commands::Level;
use super::components::Parts;
use super::disabled::notice;
use super::panel::Change;
use super::panel_pages::{Area, Blocks, Control, Page};
use super::setting::{Key, describe};
use super::setting_value::SettingKind;
use super::{AccountState, Chat, Core, Mark};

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
    // A title beside a picture, such as the overview's title beside the Discord server's icon.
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
    pub disabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Style {
    Primary,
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
    // A menu that takes any number of its options, also none.
    Choices {
        id: String,
        placeholder: String,
        // Label and value of each option.
        options: Vec<(String, String)>,
        selected: Vec<String>,
    },
    // A menu of the Discord server's members.
    Member {
        id: String,
        placeholder: String,
    },
}

pub(super) static OVERVIEW: Page = Page::new(
    "overview",
    Level::Officer,
    // The overview opens from no section, so its mark never shows.
    Mark::Blank,
    Blocks::Own(|core, panel, level| core.overview(panel, level).into()),
);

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
                disabled: false,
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
        disabled: false,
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
        let parts = match area.page().blocks {
            Blocks::Settings(heading) => {
                let mut parts = Parts::from(vec![
                    Block::Text(heading.into()),
                    Block::Divider { big: false },
                ]);
                parts.settings(self.setting_fields(panel, area));
                parts
            }
            Blocks::Topic(heading) => {
                let mut parts = Parts::from(vec![
                    Block::Text(self.page_heading(area, heading)),
                    Block::Divider { big: false },
                ]);
                parts.extend(self.sub_page_sections(panel, area, level));
                parts
            }
            Blocks::Own(blocks) => blocks(self, panel, level),
        };
        // The overview is the panel's home, with no way back.
        if area == Area::Overview {
            let attention = self.not_relaying().is_some() || !self.problems().is_empty();
            return Panel {
                color: if attention { YELLOW } else { BLURPLE },
                blocks: parts.laid_out(None, Vec::new(), &[]),
            };
        }
        let attention =
            parts.has_problem() || self.disabled().iter().any(|disabled| disabled.area == area);
        let top = self.disabled_on_top(panel, area, parts.disabled());
        let mut bottom = vec![Block::Divider { big: true }];
        bottom.extend(self.bottom_row(panel, area));
        // The list keeps room for the question of a pressed Reset to defaults, the bottom row's
        // largest form, so the question never takes the page over Discord's limit.
        let mut largest = vec![Block::Divider { big: true }];
        largest.extend(self.reset_question(panel, area));
        Panel {
            color: if attention { YELLOW } else { BLURPLE },
            blocks: parts.laid_out(top, bottom, &largest),
        }
    }

    // Back, and Reset to defaults while the page shows its settings and one is changed, or the
    // question of a pressed Reset to defaults.
    fn bottom_row(&self, panel: NonZeroU64, area: Area) -> Vec<Block> {
        match self.panels.asks(panel) {
            Some(Control::Reset(_)) => return self.reset_question(panel, area),
            Some(Control::Toggle(key)) => {
                let text = format!("Turn off {}?", key.label());
                let confirm = (Control::ConfirmOff(*key), "Turn off");
                let also = self.cancelled_by_turning_off(*key);
                return question(panel, area, text, also, confirm);
            }
            _ => {}
        }
        let inside = (area.page().back)(self, panel);
        let back = inside.clone().unwrap_or(Control::Area(area.parent()));
        let mut row = vec![button(panel, back, "Back", Style::Secondary)];
        row.extend((area.page().buttons)(self, panel));
        // A view inside the page, such as a list to check, shows none of the page's settings.
        if inside.is_none()
            && area.keys().iter().any(|&key| {
                self.settings.locked(key).is_none() && key.stored(&self.settings.get(key)).is_some()
            })
        {
            row.push(button(
                panel,
                Control::Reset(area),
                "Reset to defaults",
                Style::Danger,
            ));
        }
        vec![Block::Buttons(row)]
    }

    fn reset_question(&self, panel: NonZeroU64, area: Area) -> Vec<Block> {
        // The leaderboards are off by default.
        let also = (area.keys().contains(&Key::ColeweightLeaderboards))
            .then(|| self.cancelled_by_turning_off(Key::ColeweightLeaderboards));
        let text = "Reset all settings on this page?".into();
        let confirm = (Control::ConfirmReset(area), "Reset");
        question(panel, area, text, also.flatten(), confirm)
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
        let online = self.mark(Mark::Online);
        let hypixel = match (self.connections.minecraft(), self.bridge_account.name()) {
            (true, Some(name)) => format!("-# {online} Connected to Hypixel as {name}"),
            (true, None) => format!("-# {online} Connected to Hypixel"),
            (false, _) => self.disconnected_line(),
        };
        let relay = match (self.not_relaying(), self.settings.guild_channel()) {
            (None, Some(channel)) => format!("-# {online} Guild chat goes to <#{channel}>"),
            (reason, _) => {
                let disconnected = self.mark(Mark::Disconnected);
                format!("{disconnected} {}", reason.unwrap_or_default())
            }
        };
        format!("{hypixel}\n{relay}")
    }

    fn disconnected_line(&self) -> String {
        let disconnected = self.mark(Mark::Disconnected);
        format!("{disconnected} {}", self.connections.disconnected())
    }

    // The problems under their heading, or nothing without a problem.
    pub(super) fn needs_attention(&self) -> Option<String> {
        let problems = self.problems();
        let lines: Vec<String> = problems.iter().map(|line| format!("↳ {line}")).collect();
        let warning = self.mark(Mark::Warning);
        (!problems.is_empty())
            .then(|| format!("**{warning} NEEDS ATTENTION**\n{}", lines.join("\n")))
    }

    pub(super) fn not_relaying(&self) -> Option<&'static str> {
        match self.settings.guild_channel() {
            None => Some("Guild chat is off: no guild channel is set"),
            Some(_) if !self.connections.minecraft() => {
                Some("Guild chat is off: not connected to Hypixel")
            }
            Some(_) if self.bridge_channel(Chat::Guild).is_none() => Some("Guild chat is off"),
            Some(_) => match self.bridge_account.state() {
                Some(AccountState::OutsideGuild) => Some("Guild chat is off: not in a guild"),
                Some(AccountState::Muted) => Some("Guild chat is one-way: the account is muted"),
                Some(AccountState::Speaking) | None => None,
            },
        }
    }

    // The guild that waits for an admin, the muted bridge account, the disabled features, the
    // waitlist's missing level check, the ladder ranks out of the rank reach, the roles above the
    // bot's, and the deleted roles.
    pub(super) fn problems(&self) -> Vec<String> {
        let mut lines = Vec::from_iter(self.guild_problem());
        if self.bridge_account.state() == Some(AccountState::Muted) {
            lines.push(notice(
                &self.mark(Mark::Warning),
                "The bridge account is muted,",
                "so Discord messages don't reach the game.",
            ));
        }
        lines.extend(self.disabled_lines());
        lines.extend(self.unchecked_minimums());
        if self.settings.auto_ranks() {
            lines.extend(self.closed_ranks(&self.auto_ranks.rules));
        }
        for role in self.bot_reach().synced_roles_out_of_reach() {
            let warning = self.mark(Mark::Warning);
            lines.push(notice(
                &warning,
                "Move the bot's role",
                &format!("above <@&{role}>."),
            ));
        }
        lines.extend(self.deleted_roles());
        lines
    }

    fn deleted_roles(&self) -> Vec<String> {
        let warning = self.mark(Mark::Warning);
        let reach = self.bot_reach();
        let alert_role = (self.settings.alert_role())
            .filter(|&role| reach.deleted(role))
            .map(|_| ("The alert role".to_string(), "Channels"));
        let synced = (reach.deleted_synced_roles().into_iter()).map(|setting| match setting {
            SyncedRole::Verified => ("The verified role".to_string(), "Role sync"),
            SyncedRole::GuildMember => ("A guild member role".to_string(), "Role sync"),
            SyncedRole::Join => ("A join role".to_string(), "Role sync"),
            SyncedRole::Rank(rank) => (format!("The rank role of {rank}"), "Rank roles"),
        });
        (alert_role.into_iter().chain(synced))
            .map(|(role, page)| {
                notice(
                    &warning,
                    &format!("{role} was deleted."),
                    &format!("Pick a new one under {page}."),
                )
            })
            .collect()
    }

    // The status, then a section for each topic that the member can open.
    fn overview(&self, panel: NonZeroU64, level: Level) -> Vec<Block> {
        let mut status = self.setup_checklist(panel, level);
        if status.is_empty() {
            status.push(Block::Text(self.status_lines()));
        } else if self.connections.stopped().is_some() {
            status.insert(0, Block::Text(self.disconnected_line()));
        }
        let mut blocks = vec![
            Block::Header {
                text: self.overview_title(),
                avatar: self.access().icon(),
            },
            Block::Divider { big: false },
        ];
        blocks.extend(status);
        blocks.push(Block::Divider { big: false });
        let recommended = self.recommended(panel, level);
        if !recommended.is_empty() {
            blocks.extend(recommended);
            blocks.push(Block::Divider { big: false });
        }
        if let Some(problems) = self.needs_attention() {
            let confirm = (self.guild_confirm_button()).filter(|_| level == Level::Admin);
            blocks.push(match confirm {
                Some(button) => Block::Section {
                    text: problems,
                    button,
                },
                None => Block::Text(problems),
            });
            blocks.push(Block::Divider { big: false });
        }
        blocks.extend(self.sub_page_sections(panel, Area::Overview, level));
        blocks.push(Block::Divider { big: true });
        let mut last_line = format!("-# Hybridge {}", self.settings.version());
        if level == Level::Admin
            && let Some(change) = self.panels.history.first()
        {
            last_line.push_str(&format!(
                " · Last change by <@{}> · <t:{}:R>",
                change.member,
                unix(change.at)
            ));
        }
        blocks.push(Block::Text(last_line));
        blocks
    }

    pub(super) fn history_text(&self) -> String {
        if self.panels.history.is_empty() {
            return "-# **Recent changes**\n-# None yet.".into();
        }
        let lines: Vec<String> = self.panels.history.iter().map(history_line).collect();
        format!("-# **Recent changes**\n{}", lines.join("\n"))
    }
}

// The text, what else the change does, and the button that confirms it.
fn question(
    panel: NonZeroU64,
    area: Area,
    text: String,
    also: Option<String>,
    (confirm, label): (Control, &str),
) -> Vec<Block> {
    let also = also.map(|also| format!(" {also}")).unwrap_or_default();
    vec![
        Block::Text(format!("{text}{also}")),
        Block::Buttons(vec![
            button(panel, confirm, label, Style::Danger),
            button(
                panel,
                Control::CancelQuestion(area),
                "Cancel",
                Style::Secondary,
            ),
        ]),
    ]
}

fn history_line(change: &Change) -> String {
    let when = unix(change.at);
    let what = match Key::from_name(&change.setting) {
        // The words and the answers stay out of the history.
        Some(key) if matches!(key.kind(), SettingKind::Words | SettingKind::Answers) => {
            format!("changed the {}", key.label())
        }
        Some(key) => format!(
            "set the {} to {}",
            key.label(),
            describe(key, change.new.as_deref())
        ),
        None => format!("changed the {}", change.setting),
    };
    format!("-# <@{}> {what} · <t:{when}:R>", change.member)
}
