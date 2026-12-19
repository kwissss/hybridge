use std::num::NonZeroU64;

use super::Core;
use super::components::{BUTTONS_IN_A_ROW, MENU_OPTIONS};
use super::guild_ranks::Rank;
use super::panel_pages::{Area, Control};
use super::panel_view::{Block, PanelButton, Select, Style, button};
use super::setting::{Key, SettingValue};

// How a page shows a setting: a title, a line under it that says what the setting does, and the
// word on its control, which is the menu's placeholder or the form button's label. The setting's
// kind picks the control. A setting whose value fits on a button shows the value on the button
// beside its title and line, or in a group's row "{title}: {value}". "{value}" in the note
// becomes the setting's value.
pub(super) struct Field {
    title: &'static str,
    note: &'static str,
    control: &'static str,
    // A heading and text over the settings of a group on the page, whose buttons share rows.
    group: Option<&'static str>,
    // Whether the title and note show over the control. The page's heading can explain a
    // control instead, which keeps the page within Discord's component limit.
    line: bool,
}

pub(super) const fn field(title: &'static str, note: &'static str, control: &'static str) -> Field {
    Field {
        title,
        note,
        control,
        group: None,
        line: true,
    }
}

pub(super) const fn on_button(title: &'static str, note: &'static str) -> Field {
    field(title, note, "")
}

impl Field {
    pub(super) const fn in_group(self, group: &'static str) -> Field {
        Field {
            group: Some(group),
            ..self
        }
    }

    pub(super) const fn without_line(self) -> Field {
        Field {
            line: false,
            ..self
        }
    }
}

impl Core {
    // The page's settings in the table's order, each group under its heading.
    pub(super) fn setting_fields(&self, panel: NonZeroU64, area: Area) -> Vec<Block> {
        let mut blocks = Vec::new();
        let mut group = None;
        let mut row = false;
        for key in area.keys() {
            let next = key.field().group;
            if let Some(heading) = next.filter(|_| next != group) {
                // The page puts a divider above its settings.
                if !blocks.is_empty() {
                    blocks.push(Block::Divider { big: false });
                }
                blocks.push(Block::Text(heading.into()));
                row = false;
            }
            group = next;
            row = self.add_field(&mut blocks, panel, key, row);
        }
        blocks
    }

    // The settings in their order, where the buttons of a group's settings share rows.
    pub(super) fn some_setting_fields(&self, panel: NonZeroU64, keys: &[Key]) -> Vec<Block> {
        let mut blocks = Vec::new();
        let mut row = false;
        for &key in keys {
            row = self.add_field(&mut blocks, panel, key, row);
        }
        blocks
    }

    // Adds the setting's blocks, and a group's button to the last row when that is a row of value
    // buttons. Says whether the setting added a button to a row.
    fn add_field(&self, blocks: &mut Vec<Block>, panel: NonZeroU64, key: Key, row: bool) -> bool {
        if !self.settings.in_use(key) {
            return row;
        }
        let grouped = key.field().group.is_some();
        let Some(button) = self.value_button(panel, key).filter(|_| grouped) else {
            blocks.extend(self.setting_field(panel, key));
            return false;
        };
        match blocks.last_mut() {
            Some(Block::Buttons(buttons)) if row && buttons.len() < BUTTONS_IN_A_ROW => {
                buttons.push(button)
            }
            _ => blocks.push(Block::Buttons(vec![button])),
        }
        true
    }

    // The button that shows the setting's value and changes it, for a value that fits on one.
    fn value_button(&self, panel: NonZeroU64, key: Key) -> Option<PanelButton> {
        if self.settings.locked(key).is_some() {
            return None;
        }
        let value = self.settings.get(key);
        let shown = value.on_button()?;
        let field = key.field();
        let label = match field.group {
            Some(_) => format!("{}: {shown}", field.title),
            None => capitalized(&shown),
        };
        Some(match value {
            SettingValue::Flag(on) => button(
                panel,
                Control::Toggle(key),
                &label,
                if on { Style::Success } else { Style::Secondary },
            ),
            _ => button(panel, Control::Form(key), &label, Style::Secondary),
        })
    }

    pub(super) fn setting_field(&self, panel: NonZeroU64, key: Key) -> Vec<Block> {
        self.with_disabled(panel, key, self.setting_blocks(panel, key))
    }

    fn setting_blocks(&self, panel: NonZeroU64, key: Key) -> Vec<Block> {
        if !self.settings.in_use(key) {
            return Vec::new();
        }
        let field = key.field();
        let value = self.settings.get(key);
        let described = value.describe();
        let note = field.note.replace("{value}", &described);
        let line = if note.is_empty() {
            format!("**{}**", field.title)
        } else {
            format!("**{}**\n{note}", field.title)
        };
        if let Some(button) = self.value_button(panel, key) {
            return vec![match field.group {
                Some(_) => Block::Buttons(vec![button]),
                None => Block::Section { text: line, button },
            }];
        }
        if let Some(variable) = self.settings.locked(key) {
            // A note that shows the value itself would show it twice.
            let note = if note.is_empty() || note == described {
                String::new()
            } else {
                format!("\n{note}")
            };
            return vec![Block::Text(format!(
                "**{}: {described}** 🔒{note}\n-# Set by `{variable}` on the host.",
                field.title
            ))];
        }
        let mut blocks = Vec::new();
        if field.line {
            blocks.push(Block::Text(line.clone()));
        }
        let id = Control::Set(key).id(panel);
        let placeholder = field.control.to_string();
        let roles = |selected: Vec<NonZeroU64>, max: usize| {
            Block::Select(Select::Roles {
                id: id.clone(),
                placeholder: placeholder.clone(),
                selected,
                max: max as u8,
            })
        };
        blocks.push(match value {
            SettingValue::Channel(selected) | SettingValue::ChannelOrGuild(selected) => {
                Block::Select(Select::Channel {
                    id,
                    placeholder,
                    selected,
                })
            }
            SettingValue::Role(selected) => roles(selected.into_iter().collect(), 1),
            SettingValue::Roles(selected) => roles(selected, MENU_OPTIONS),
            SettingValue::Links(_) | SettingValue::Logins(_) | SettingValue::Style(_) => {
                Block::Select(Select::Choice {
                    id,
                    placeholder,
                    options: key.kind().menu(),
                    selected: value.encode(),
                })
            }
            SettingValue::Ranks(ranks) => {
                blocks.extend(self.rank_roles(panel, &ranks));
                return blocks;
            }
            // The page draws a button for each rank.
            SettingValue::RankList(_) => return blocks,
            _ => {
                return vec![Block::Section {
                    text: line,
                    button: button(panel, Control::Form(key), field.control, Style::Secondary),
                }];
            }
        });
        blocks
    }

    fn rank_roles(&self, panel: NonZeroU64, set: &[(Rank, NonZeroU64)]) -> Vec<Block> {
        let picker = self.every_rank_picker(set.iter().map(|(rank, _)| rank));
        let mut blocks: Vec<Block> = picker
            .note
            .map(|note| Block::Text(note.into()))
            .into_iter()
            .collect();
        for rank in picker.ranks {
            let selected = set
                .iter()
                .filter(|(name, _)| *name == rank.name)
                .map(|(_, role)| *role)
                .collect();
            blocks.push(Block::Select(Select::Roles {
                id: Control::Rank(rank.name.clone()).id(panel),
                placeholder: format!("Role for {}", rank.name),
                selected,
                max: 1,
            }));
        }
        blocks
    }
}

fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}
