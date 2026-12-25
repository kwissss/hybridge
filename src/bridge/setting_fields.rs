use std::num::NonZeroU64;

use super::components::{BUTTONS_IN_A_ROW, MENU_OPTIONS};
use super::disabled::{Feature, disabled_under};
use super::guild_ranks::Rank;
use super::panel_pages::{Area, Control};
use super::panel_view::{Block, PanelButton, Select, Style, button};
use super::setting::{Key, SettingValue};
use super::setting_value::SettingKind;
use super::{Core, Mark};

// How a page shows a setting: a title, a line under it that says what the setting does, and the
// word on its control, which is the menu's placeholder or the form button's label. The setting's
// kind picks the control. A setting whose value fits on a button shows the value on the button
// beside its title and line, or in a group's row "{title}: {value}". "{value}" in the note
// becomes the setting's value.
pub(super) struct Field {
    pub(super) title: &'static str,
    note: &'static str,
    control: &'static str,
    // A heading and text over the settings of a group on the page, whose buttons share rows.
    group: Option<&'static str>,
    // Whether the title and note show over the control. The page's heading can explain a
    // control instead, which keeps the page within Discord's component limit.
    line: bool,
    // What the setting covers besides the switch that it belongs to.
    also_for: Option<&'static str>,
}

pub(super) const fn field(title: &'static str, note: &'static str, control: &'static str) -> Field {
    Field {
        title,
        note,
        control,
        group: None,
        line: true,
        also_for: None,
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

    pub(super) const fn also_for(self, what: &'static str) -> Field {
        Field {
            also_for: Some(what),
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

// A page's setting rows, and the features whose disabled lines they show.
#[derive(Default)]
pub(super) struct SettingRows {
    pub(super) blocks: Vec<Block>,
    pub(super) disabled: Vec<Feature>,
}

impl Core {
    // The page's settings in the table's order, each group under its heading.
    pub(super) fn setting_fields(&self, panel: NonZeroU64, area: Area) -> SettingRows {
        let mut rows = SettingRows::default();
        let mut group = None;
        let mut row = false;
        for key in area.keys() {
            let next = key.field().group;
            if let Some(heading) = next.filter(|_| next != group) {
                // The page puts a divider above its settings.
                if !rows.blocks.is_empty() {
                    rows.blocks.push(Block::Divider { big: false });
                }
                rows.blocks.push(Block::Text(heading.into()));
                row = false;
            }
            group = next;
            row = self.add_field(&mut rows, panel, key, row);
        }
        rows
    }

    // The settings in their order, where the buttons of a group's settings share rows.
    pub(super) fn some_setting_fields(&self, panel: NonZeroU64, keys: &[Key]) -> SettingRows {
        let mut rows = SettingRows::default();
        let mut row = false;
        for &key in keys {
            row = self.add_field(&mut rows, panel, key, row);
        }
        rows
    }

    // Adds the setting's blocks, or a group's button to the last row when that is a row of value
    // buttons, and the lines of its disabled features under them. Says whether the setting added
    // a button to a row.
    fn add_field(&self, rows: &mut SettingRows, panel: NonZeroU64, key: Key, row: bool) -> bool {
        if !self.settings.in_use(key) {
            return row;
        }
        let disabled = self.disabled_of(key);
        let field = key.field();
        let arrow = if key.belongs().is_some() { "↳ " } else { "" };
        // A button's label cannot show an app emoji, so it keeps the Unicode sign.
        let (label, title) = if disabled.is_empty() {
            let title = format!("{arrow}{}", field.title);
            (title.clone(), title)
        } else {
            (
                format!("{arrow}⚠️ {}", field.title),
                format!("{arrow}{} {}", self.mark(Mark::Warning), field.title),
            )
        };
        let joined = match self.value_button(panel, key, &label) {
            Some(button) if field.group.is_some() => {
                match rows.blocks.last_mut() {
                    Some(Block::Buttons(buttons)) if row && buttons.len() < BUTTONS_IN_A_ROW => {
                        buttons.push(button)
                    }
                    _ => rows.blocks.push(Block::Buttons(vec![button])),
                }
                true
            }
            button => {
                let blocks = self.setting_blocks(panel, key, &title, button);
                if blocks.is_empty() {
                    return false;
                }
                rows.blocks.extend(blocks);
                false
            }
        };
        if disabled.is_empty() {
            return joined;
        }
        let warning = self.mark(Mark::Warning);
        rows.blocks
            .push(disabled_under(panel, key, &disabled, &warning));
        rows.disabled
            .extend(disabled.iter().map(|disabled| disabled.feature));
        false
    }

    // The button that shows the setting's value and changes it, for a value that fits on one.
    fn value_button(&self, panel: NonZeroU64, key: Key, title: &str) -> Option<PanelButton> {
        if self.settings.locked(key).is_some() {
            return None;
        }
        let value = self.settings.get(key);
        let shown = value.on_button()?;
        let label = match (key.field().group, &value) {
            (Some(_), _) => format!("{title}: {shown}"),
            // The prefix is shown as typed, because a command matches it only in that case.
            (None, SettingValue::Prefix(_)) => shown,
            (None, _) => capitalized(&shown),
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

    // The blocks of a setting outside a group's row of buttons.
    fn setting_blocks(
        &self,
        panel: NonZeroU64,
        key: Key,
        title: &str,
        on_button: Option<PanelButton>,
    ) -> Vec<Block> {
        let field = key.field();
        let value = self.settings.get(key);
        let described = value.describe();
        let plain = field.note.replace("{value}", &described);
        let note = for_switch(key, plain.clone());
        let line = if note.is_empty() {
            format!("**{title}**")
        } else {
            format!("**{title}**\n{note}")
        };
        if let Some(button) = on_button {
            return vec![Block::Section { text: line, button }];
        }
        if let Some(variable) = self.settings.locked(key) {
            // A note that shows the value itself would show it twice.
            let note = for_switch(
                key,
                if plain == described {
                    String::new()
                } else {
                    plain
                },
            );
            let note = if note.is_empty() {
                String::new()
            } else {
                format!("\n{note}")
            };
            return vec![Block::Text(format!(
                "**{title}: {described}** 🔒{note}\n-# {}",
                set_on_host(variable)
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
            SettingValue::Pick(choice, choices) => Block::Select(Select::Choice {
                id,
                placeholder,
                options: choices.menu(),
                selected: choice.word.into(),
            }),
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
        let mut blocks: Vec<Block> = picker.note.map(Block::Text).into_iter().collect();
        for rank in picker.ranks {
            let selected = set
                .iter()
                .filter(|(name, _)| *name == rank.name)
                .map(|(_, role)| *role)
                .collect();
            blocks.push(Block::Select(Select::Roles {
                id: Control::Rank(rank.name.clone()).id(panel),
                placeholder: format!("Role for {}", rank.name.as_str()),
                selected,
                max: 1,
            }));
        }
        blocks
    }
}

// Where the value of a setting comes from that nobody can change on Discord.
pub(super) fn set_on_host(variable: &str) -> String {
    format!("Set by `{variable}` on the host.")
}

// The note of a setting that belongs to a switch starts with the switch's name. A setting of a
// menu, such as the chat look, shows on the menu's own page, so its note leaves the name out.
fn for_switch(key: Key, note: String) -> String {
    let Some(belongs) = key
        .belongs()
        .filter(|b| b.switch.kind() == SettingKind::Flag)
    else {
        return note;
    };
    let title = belongs.switch.field().title;
    let mut chars = title.chars();
    // A label that starts with a capital letter, as in an audit entry, starts with a name.
    let named = belongs.switch.label().starts_with(char::is_uppercase);
    let mut switch: String = match chars.next() {
        Some(first) if !named => first.to_lowercase().chain(chars).collect(),
        _ => title.into(),
    };
    if let Some(also) = key.field().also_for {
        switch.push_str(&format!(" and {also}"));
    }
    if note.is_empty() {
        format!("For {switch}.")
    } else {
        format!("For {switch}: {note}")
    }
}

pub(super) fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}
