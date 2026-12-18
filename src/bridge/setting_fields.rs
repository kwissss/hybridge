use std::num::NonZeroU64;

use super::Core;
use super::components::MENU_OPTIONS;
use super::panel_pages::{Area, Control};
use super::panel_view::{Block, Select, Style, button};
use super::setting::{Key, SettingValue};

// How a page shows a setting: a title, a note after it, and the word on its control, which is
// the menu's placeholder, the toggle's name, or the form button's label. The setting's kind
// picks the control. "{value}" in the title or the note becomes the setting's value.
pub(super) struct Field {
    title: &'static str,
    note: &'static str,
    control: &'static str,
    // A heading and text over the settings of a group on the page.
    group: Option<&'static str>,
}

pub(super) const fn field(title: &'static str, note: &'static str, control: &'static str) -> Field {
    Field {
        title,
        note,
        control,
        group: None,
    }
}

impl Field {
    pub(super) const fn in_group(self, group: &'static str) -> Field {
        Field {
            group: Some(group),
            ..self
        }
    }
}

impl Core {
    // The page's settings in the table's order, each group under its heading.
    pub(super) fn setting_fields(&self, panel: NonZeroU64, area: Area) -> Vec<Block> {
        let mut blocks = Vec::new();
        let mut group = None;
        for key in area.keys() {
            let next = key.field().group;
            if let Some(heading) = next.filter(|_| next != group) {
                blocks.push(Block::Divider { big: false });
                blocks.push(Block::Text(heading.into()));
            }
            group = next;
            blocks.extend(self.setting_field(panel, key));
        }
        blocks
    }

    pub(super) fn setting_field(&self, panel: NonZeroU64, key: Key) -> Vec<Block> {
        let field = key.field();
        let value = self.settings.get(key);
        let described = value.describe();
        let title = field.title.replace("{value}", &described);
        if let Some(variable) = self.settings.locked(key) {
            return vec![Block::Text(format!(
                "**{title}** 🔒 {described}\n-# Set by `{variable}`, so it cannot change here."
            ))];
        }
        let note = field.note.replace("{value}", &described);
        let mut blocks = vec![Block::Text(format!("**{title}** · {note}"))];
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
            SettingValue::Flag(on) => Block::Buttons(vec![button(
                panel,
                Control::Toggle(key),
                &format!("{}: {}", field.control, described),
                if on { Style::Success } else { Style::Secondary },
            )]),
            SettingValue::Links(_) => Block::Select(Select::Choice {
                id,
                placeholder,
                options: vec![
                    ("Pridge links".into(), "pridge".into()),
                    ("[link] and [image]".into(), "none".into()),
                ],
                selected: value.encode(),
            }),
            SettingValue::Logins(_) => Block::Select(Select::Choice {
                id,
                placeholder,
                options: vec![
                    ("All logins and logouts".into(), "on".into()),
                    ("Only each player's latest".into(), "latest".into()),
                    ("Off".into(), "off".into()),
                ],
                selected: value.encode(),
            }),
            SettingValue::Style(_) => Block::Select(Select::Choice {
                id,
                placeholder,
                options: vec![
                    ("Embed with head and name".into(), "embed".into()),
                    ("Card with name".into(), "card".into()),
                    ("Card as the player".into(), "player_card".into()),
                    ("Text as the player".into(), "player".into()),
                ],
                selected: value.encode(),
            }),
            SettingValue::Ranks(ranks) => {
                blocks.extend(self.rank_roles(panel, &ranks));
                return blocks;
            }
            // The page draws a button for each rank.
            SettingValue::RankList(_) => return blocks,
            _ => Block::Buttons(vec![button(
                panel,
                Control::Form(key),
                field.control,
                Style::Secondary,
            )]),
        });
        blocks
    }

    fn rank_roles(&self, panel: NonZeroU64, set: &[(String, NonZeroU64)]) -> Vec<Block> {
        let mut blocks = Vec::new();
        let mut ranks = self.guild_ranks().names().to_vec();
        for (rank, _) in set {
            if !ranks.contains(rank) {
                ranks.push(rank.clone());
            }
        }
        if !self.member_list_known() {
            blocks.push(Block::Text(
                if self.connections.minecraft() {
                    "-# Reading the guild's ranks from its member list…"
                } else {
                    "-# The guild's ranks show once the bridge is connected to Hypixel."
                }
                .into(),
            ));
        }
        for rank in ranks {
            let selected = set
                .iter()
                .filter(|(name, _)| *name == rank)
                .map(|(_, role)| *role)
                .collect();
            blocks.push(Block::Select(Select::Roles {
                id: Control::Rank(rank.clone()).id(panel),
                placeholder: format!("Role for {rank}"),
                selected,
                max: 1,
            }));
        }
        blocks
    }
}
