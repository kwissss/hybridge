use std::num::NonZeroU64;
use std::sync::Arc;

use tokio::sync::OnceCell;
use tracing::warn;
use twilight_cache_inmemory::{DefaultInMemoryCache, ResourceType};
use twilight_http::Client;
use twilight_model::application::interaction::application_command::CommandOptionValue;
use twilight_model::application::interaction::modal::ModalInteractionComponent;
use twilight_model::application::interaction::{
    Interaction as DiscordInteraction, InteractionData,
};
use twilight_model::channel::ChannelType;
use twilight_model::channel::message::component::{
    ActionRow, Button as DiscordButton, ButtonStyle, Component, Container, Label, Section,
    SelectDefaultValue, SelectMenu, SelectMenuOption, SelectMenuType, Separator,
    SeparatorSpacingSize, TextDisplay, TextInput, TextInputStyle, Thumbnail, UnfurledMediaItem,
};
use twilight_model::channel::message::{AllowedMentions, MessageFlags};
use twilight_model::guild::Permissions;
use twilight_model::http::interaction::{
    InteractionResponse, InteractionResponseData, InteractionResponseType,
};
use twilight_model::id::Id;
use twilight_model::id::marker::{ApplicationMarker, GuildMarker, UserMarker};
use twilight_model::user::User;

use super::http::send;
use crate::bridge::{
    Block, BotAccess, Event, FormField, Interaction, Panel, PanelButton, PanelInput, PanelResponse,
    Select, Style,
};

// The bot's access needs its own member and roles, and the panel needs its avatar.
pub const CACHED: ResourceType = ResourceType::CHANNEL
    .union(ResourceType::ROLE)
    .union(ResourceType::MEMBER)
    .union(ResourceType::GUILD)
    .union(ResourceType::USER_CURRENT);

// /config, its subcommands, and every control and form of a panel.
pub fn is_panel(interaction: &DiscordInteraction) -> bool {
    match &interaction.data {
        Some(InteractionData::ApplicationCommand(data)) => data.name == "config",
        Some(InteractionData::MessageComponent(data)) => data.custom_id.starts_with("cfg:"),
        Some(InteractionData::ModalSubmit(data)) => data.custom_id.starts_with("cfg:"),
        _ => false,
    }
}

fn typed(component: &ModalInteractionComponent) -> Option<String> {
    match component {
        ModalInteractionComponent::TextInput(input) => Some(input.value.clone()),
        ModalInteractionComponent::Label(label) => typed(&label.component),
        ModalInteractionComponent::ActionRow(row) => row.components.iter().find_map(typed),
        _ => None,
    }
}

// The bot's access goes first, so the panel's warnings are current.
pub fn events(
    interaction: &DiscordInteraction,
    cache: &DefaultInMemoryCache,
    own_id: Option<Id<UserMarker>>,
) -> Vec<Event> {
    // A panel belongs to a Discord server.
    let (Some(user), Some(server)) = (interaction.author(), interaction.guild_id) else {
        return Vec::new();
    };
    let (control, values) = match &interaction.data {
        Some(InteractionData::ApplicationCommand(data)) => {
            let area = data.options.iter().find_map(|option| match &option.value {
                CommandOptionValue::String(area) => Some(area.as_str()),
                _ => None,
            });
            (format!("open:{}", area.unwrap_or("overview")), Vec::new())
        }
        Some(InteractionData::MessageComponent(data)) => {
            (data.custom_id.clone(), data.values.clone())
        }
        Some(InteractionData::ModalSubmit(modal)) => (
            modal.custom_id.clone(),
            modal.components.iter().filter_map(typed).collect(),
        ),
        _ => return Vec::new(),
    };
    let member = interaction.member.as_ref();
    let manager = member
        .and_then(|member| member.permissions)
        .is_some_and(|permissions| {
            permissions.intersects(Permissions::MANAGE_GUILD | Permissions::ADMINISTRATOR)
        });
    let input = PanelInput {
        interaction: Interaction {
            id: interaction.id.into_nonzero(),
            token: interaction.token.clone(),
        },
        control,
        values,
        user: user.id.into_nonzero(),
        name: super::discord_user(user, member, false).display_name,
        avatar: avatar(user),
        roles: member
            .map(|member| {
                member
                    .roles
                    .iter()
                    .map(|role| role.into_nonzero())
                    .collect()
            })
            .unwrap_or_default(),
        manager,
        server: server.into_nonzero(),
    };
    vec![
        Event::BotAccess {
            server: server.into_nonzero(),
            access: bot_access(server, interaction, cache, own_id),
        },
        Event::PanelInput(input),
    ]
}

fn bot_access(
    server: Id<GuildMarker>,
    interaction: &DiscordInteraction,
    cache: &DefaultInMemoryCache,
    own_id: Option<Id<UserMarker>>,
) -> BotAccess {
    let permissions = interaction.app_permissions.unwrap_or(Permissions::empty());
    match own_id {
        Some(bot) => access(server, permissions, cache, bot),
        None => BotAccess {
            manage_roles: granted(permissions, Permissions::MANAGE_ROLES),
            manage_nicknames: granted(permissions, Permissions::MANAGE_NICKNAMES),
            ..BotAccess::default()
        },
    }
}

// The bot's access after a change on the server, or None while the cache cannot tell it.
pub fn server_access(
    guild: Id<GuildMarker>,
    cache: &DefaultInMemoryCache,
    bot: Id<UserMarker>,
) -> Option<BotAccess> {
    let permissions = cache.permissions().root(bot, guild).ok()?;
    Some(access(guild, permissions, cache, bot))
}

fn granted(permissions: Permissions, wanted: Permissions) -> bool {
    permissions.intersects(Permissions::ADMINISTRATOR | wanted)
}

// Discord's own picture for a member without an avatar comes from the ID, or from the
// discriminator of an account that still has one.
fn avatar(user: &User) -> String {
    let id = user.id;
    match (user.avatar, user.discriminator) {
        (Some(hash), _) => format!("https://cdn.discordapp.com/avatars/{id}/{hash}.png?size=128"),
        (None, 0) => format!(
            "https://cdn.discordapp.com/embed/avatars/{}.png",
            (id.get() >> 22) % 6
        ),
        (None, discriminator) => format!(
            "https://cdn.discordapp.com/embed/avatars/{}.png",
            discriminator % 5
        ),
    }
}

fn access(
    guild: Id<GuildMarker>,
    permissions: Permissions,
    cache: &DefaultInMemoryCache,
    bot: Id<UserMarker>,
) -> BotAccess {
    let mut access = BotAccess {
        manage_roles: granted(permissions, Permissions::MANAGE_ROLES),
        manage_nicknames: granted(permissions, Permissions::MANAGE_NICKNAMES),
        ..BotAccess::default()
    };
    if let Some(user) = cache.current_user().filter(|user| user.id == bot)
        && let Some(hash) = user.avatar
    {
        access.avatar = Some(format!(
            "https://cdn.discordapp.com/avatars/{bot}/{hash}.png?size=128"
        ));
    }
    let roles: Vec<_> = cache
        .guild_roles(guild)
        .map(|ids| ids.iter().copied().collect())
        .unwrap_or_default();
    for id in roles {
        if let Some(role) = cache.role(id) {
            access
                .role_positions
                .insert(id.into_nonzero(), role.position);
        }
    }
    if let Some(member) = cache.member(guild, bot) {
        access.top_role = member
            .roles()
            .iter()
            .filter_map(|role| cache.role(*role).map(|role| role.position))
            .max()
            .unwrap_or(0);
    }
    let channels: Vec<_> = cache
        .guild_channels(guild)
        .map(|ids| ids.iter().copied().collect())
        .unwrap_or_default();
    for channel in channels {
        if let Ok(permissions) = cache.permissions().in_channel(bot, channel) {
            let can = permissions.contains(Permissions::VIEW_CHANNEL | Permissions::SEND_MESSAGES);
            access.channels.insert(channel.into_nonzero(), can);
            let webhooks = permissions.contains(Permissions::MANAGE_WEBHOOKS);
            access.webhooks.insert(channel.into_nonzero(), webhooks);
        }
    }
    access
}

// Panels need no heads, so they get a poster of their own.
pub struct PanelPoster {
    client: Arc<Client>,
    application_id: OnceCell<Id<ApplicationMarker>>,
}

impl PanelPoster {
    pub fn new(client: Arc<Client>) -> Self {
        Self {
            client,
            application_id: OnceCell::new(),
        }
    }

    async fn application_id(&self) -> Option<Id<ApplicationMarker>> {
        let fetched = self
            .application_id
            .get_or_try_init(|| async {
                let application = send(&self.client, self.client.current_user_application())
                    .await?
                    .model()
                    .await?;
                Ok::<_, Box<dyn std::error::Error + Send + Sync>>(application.id)
            })
            .await;
        fetched
            .inspect_err(|err| warn!(error = %err, "cannot read the Discord application"))
            .ok()
            .copied()
    }

    pub async fn respond(&self, interaction: Interaction, response: PanelResponse) {
        let Some(application_id) = self.application_id().await else {
            return;
        };
        let (kind, data) = match response {
            PanelResponse::Open(panel) => (
                InteractionResponseType::ChannelMessageWithSource,
                panel_data(&panel),
            ),
            PanelResponse::Update(panel) => {
                (InteractionResponseType::UpdateMessage, panel_data(&panel))
            }
            PanelResponse::Form { id, title, fields } => {
                (InteractionResponseType::Modal, form_data(id, title, fields))
            }
        };
        let response = InteractionResponse {
            kind,
            data: Some(data),
        };
        let result = send(
            &self.client,
            self.client.interaction(application_id).create_response(
                Id::from(interaction.id),
                &interaction.token,
                &response,
            ),
        )
        .await;
        if let Err(err) = result {
            warn!(error = %err, "cannot answer in a settings panel");
        }
    }

    // A member who blocks DMs from server members makes this fail, so the caller falls back.
    pub async fn direct_message(
        &self,
        member: NonZeroU64,
        panel: &Panel,
        below: Option<&str>,
    ) -> bool {
        let mut components = components(panel);
        components.extend(below.map(text));
        let sent = async {
            let channel = send(
                &self.client,
                self.client.create_private_channel(Id::from(member)),
            )
            .await?
            .model()
            .await?;
            send(
                &self.client,
                self.client
                    .create_message(channel.id)
                    .flags(MessageFlags::IS_COMPONENTS_V2 | MessageFlags::SUPPRESS_NOTIFICATIONS)
                    .components(&components)
                    .allowed_mentions(Some(&AllowedMentions::default())),
            )
            .await?;
            Ok::<_, Box<dyn std::error::Error + Send + Sync>>(())
        }
        .await;
        sent.inspect_err(|err| warn!(error = %err, "cannot send a DM"))
            .is_ok()
    }

    pub async fn reply(&self, channel: NonZeroU64, message: NonZeroU64, panel: &Panel) -> bool {
        let result = send(
            &self.client,
            self.client
                .create_message(Id::from(channel))
                // twilight checks the components against the flags set before them.
                .flags(MessageFlags::IS_COMPONENTS_V2)
                .components(&components(panel))
                .allowed_mentions(Some(&AllowedMentions::default()))
                .reply(Id::from(message)),
        )
        .await;
        result
            .inspect_err(|err| warn!(error = %err, "cannot reply with a panel"))
            .is_ok()
    }

    pub async fn edit(&self, token: &str, panel: &Panel) {
        let Some(application_id) = self.application_id().await else {
            return;
        };
        let components = components(panel);
        let result = send(
            &self.client,
            self.client
                .interaction(application_id)
                .update_response(token)
                .components(Some(&components)),
        )
        .await;
        if let Err(err) = result {
            warn!(error = %err, "cannot close a settings panel");
        }
    }
}

fn panel_data(panel: &Panel) -> InteractionResponseData {
    InteractionResponseData {
        allowed_mentions: Some(AllowedMentions::default()),
        components: Some(components(panel)),
        flags: Some(MessageFlags::IS_COMPONENTS_V2),
        ..InteractionResponseData::default()
    }
}

fn components(panel: &Panel) -> Vec<Component> {
    vec![Component::Container(Container {
        accent_color: Some(Some(panel.color)),
        components: panel.blocks.iter().map(block).collect(),
        id: None,
        spoiler: None,
    })]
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
        disabled: false,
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
fn form_data(id: String, title: String, fields: Vec<FormField>) -> InteractionResponseData {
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
