use twilight_model::channel::ChannelType;
use twilight_model::channel::message::component::{
    ActionRow, Button as DiscordButton, ButtonStyle, Component, Container, Label, Section,
    SelectDefaultValue, SelectMenu, SelectMenuOption, SelectMenuType, Separator,
    SeparatorSpacingSize, TextDisplay, TextInput, TextInputStyle, Thumbnail, UnfurledMediaItem,
};
use twilight_model::channel::message::{AllowedMentions, MessageFlags};
use twilight_model::http::interaction::InteractionResponseData;
use twilight_model::id::Id;

use crate::bridge::{Block, FormField, Panel, PanelButton, Select, Style};

pub(super) fn panel_data(panel: &Panel) -> InteractionResponseData {
    InteractionResponseData {
        allowed_mentions: Some(AllowedMentions::default()),
        components: Some(components(panel)),
        flags: Some(MessageFlags::IS_COMPONENTS_V2),
        ..InteractionResponseData::default()
    }
}

pub(super) fn components(panel: &Panel) -> Vec<Component> {
    vec![Component::Container(Container {
        accent_color: Some(Some(panel.color)),
        components: panel.blocks.iter().map(block).collect(),
        id: None,
        spoiler: None,
    })]
}

// Discord's limit of 40 counts the nested components too.
pub(super) fn count(components: &[Component]) -> usize {
    components
        .iter()
        .map(|component| {
            1 + match component {
                Component::ActionRow(row) => count(&row.components),
                Component::Container(container) => count(&container.components),
                Component::Section(section) => {
                    count(&section.components) + count(std::slice::from_ref(&section.accessory))
                }
                Component::Label(label) => count(std::slice::from_ref(&label.component)),
                _ => 0,
            }
        })
        .sum()
}

pub(super) fn text(content: &str) -> Component {
    Component::TextDisplay(TextDisplay {
        content: content.into(),
        id: None,
    })
}

fn row(components: Vec<Component>) -> Component {
    Component::ActionRow(ActionRow {
        components,
        id: None,
    })
}

// component_count in src/bridge/components.rs counts what this draws, so the two must match.
fn block(block: &Block) -> Component {
    match block {
        Block::Header {
            text: content,
            avatar: Some(avatar),
        } => Component::Section(Section {
            accessory: Box::new(Component::Thumbnail(Thumbnail {
                description: None,
                id: None,
                media: UnfurledMediaItem {
                    content_type: None,
                    height: None,
                    proxy_url: None,
                    url: avatar.clone(),
                    width: None,
                },
                spoiler: None,
            })),
            components: vec![text(content)],
            id: None,
        }),
        Block::Header {
            text: content,
            avatar: None,
        }
        | Block::Text(content) => text(content),
        Block::Divider { big } => Component::Separator(Separator {
            divider: Some(true),
            id: None,
            spacing: Some(if *big {
                SeparatorSpacingSize::Large
            } else {
                SeparatorSpacingSize::Small
            }),
        }),
        Block::Section {
            text: content,
            button: control,
        } => Component::Section(Section {
            accessory: Box::new(button(control)),
            components: vec![text(content)],
            id: None,
        }),
        Block::Buttons(buttons) => row(buttons.iter().map(button).collect()),
        Block::Select(select) => row(vec![menu(select)]),
    }
}

fn button(button: &PanelButton) -> Component {
    Component::Button(DiscordButton {
        custom_id: Some(button.id.clone()),
        disabled: button.disabled,
        emoji: None,
        id: None,
        label: Some(button.label.clone()),
        sku_id: None,
        style: match button.style {
            Style::Secondary => ButtonStyle::Secondary,
            Style::Success => ButtonStyle::Success,
            Style::Danger => ButtonStyle::Danger,
        },
        url: None,
    })
}

fn menu(select: &Select) -> Component {
    let base = |custom_id: &str, kind: SelectMenuType, placeholder: &str| SelectMenu {
        channel_types: None,
        custom_id: custom_id.into(),
        default_values: None,
        disabled: false,
        id: None,
        kind,
        max_values: Some(1),
        min_values: Some(0),
        options: None,
        placeholder: Some(placeholder.into()),
        required: None,
    };
    Component::SelectMenu(match select {
        Select::Channel {
            id,
            placeholder,
            selected,
        } => SelectMenu {
            channel_types: Some(vec![ChannelType::GuildText, ChannelType::GuildAnnouncement]),
            default_values: selected
                .map(|channel| vec![SelectDefaultValue::Channel(Id::from(channel))]),
            ..base(id, SelectMenuType::Channel, placeholder)
        },
        Select::Roles {
            id,
            placeholder,
            selected,
            max,
        } => SelectMenu {
            default_values: (!selected.is_empty()).then(|| {
                selected
                    .iter()
                    .map(|&role| SelectDefaultValue::Role(Id::from(role)))
                    .collect()
            }),
            max_values: Some(*max),
            ..base(id, SelectMenuType::Role, placeholder)
        },
        Select::Choice {
            id,
            placeholder,
            options,
            selected,
        } => SelectMenu {
            min_values: Some(1),
            options: Some(
                options
                    .iter()
                    .map(|(label, value)| SelectMenuOption {
                        default: value == selected,
                        description: None,
                        emoji: None,
                        label: label.clone(),
                        value: value.clone(),
                    })
                    .collect(),
            ),
            ..base(id, SelectMenuType::Text, placeholder)
        },
    })
}

#[expect(
    deprecated,
    reason = "twilight's TextInput still has the deprecated label field, and a literal must set it"
)]
pub(super) fn form_data(
    id: String,
    title: String,
    fields: Vec<FormField>,
) -> InteractionResponseData {
    let components = fields
        .into_iter()
        .enumerate()
        .map(|(index, field)| {
            let input = Component::TextInput(TextInput {
                custom_id: format!("field{index}"),
                id: None,
                label: None,
                max_length: Some(field.max_length),
                min_length: None,
                placeholder: None,
                required: Some(field.required),
                style: if field.long {
                    TextInputStyle::Paragraph
                } else {
                    TextInputStyle::Short
                },
                value: (!field.value.is_empty()).then_some(field.value),
            });
            Component::Label(Label {
                component: Box::new(input),
                description: None,
                id: None,
                label: field.label,
            })
        })
        .collect();
    InteractionResponseData {
        components: Some(components),
        custom_id: Some(id),
        title: Some(title),
        ..InteractionResponseData::default()
    }
}
