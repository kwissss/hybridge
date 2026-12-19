use std::num::NonZeroU64;
use std::sync::Arc;

use tracing::{debug, warn};
use twilight_cache_inmemory::{DefaultInMemoryCache, ResourceType};
use twilight_http::Client;
use twilight_model::application::interaction::application_command::CommandOptionValue;
use twilight_model::application::interaction::modal::ModalInteractionComponent;
use twilight_model::application::interaction::{
    Interaction as DiscordInteraction, InteractionData,
};
use twilight_model::channel::message::{AllowedMentions, MessageFlags};
use twilight_model::guild::{PartialMember, Permissions};
use twilight_model::http::interaction::{InteractionResponse, InteractionResponseType};
use twilight_model::id::Id;
use twilight_model::id::marker::{ApplicationMarker, GuildMarker, UserMarker};
use twilight_model::user::User;

use super::application::Application;
use super::http::{send, send_counted};
use super::panel_components::{components, form_data, panel_data, text};
use crate::bridge::{
    BotAccess, Event, InputKind, Interaction, Panel, PanelInput, PanelResponse, component_count,
};
use crate::telemetry;

// The bot's access needs its own member and roles, and the panel needs the server's icon.
pub const CACHED: ResourceType = ResourceType::CHANNEL
    .union(ResourceType::ROLE)
    .union(ResourceType::MEMBER)
    .union(ResourceType::GUILD);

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

// Discord's Manage Server permission makes a member an admin of the bridge.
pub fn manages_server(member: Option<&PartialMember>) -> bool {
    member
        .and_then(|member| member.permissions)
        .is_some_and(|permissions| {
            permissions.intersects(Permissions::MANAGE_GUILD | Permissions::ADMINISTRATOR)
        })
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
    let (kind, control, values) = match &interaction.data {
        Some(InteractionData::ApplicationCommand(data)) => {
            let area = data.options.iter().find_map(|option| match &option.value {
                CommandOptionValue::String(area) => Some(area.as_str()),
                _ => None,
            });
            let control = format!("open:{}", area.unwrap_or("overview"));
            (InputKind::Command, control, Vec::new())
        }
        Some(InteractionData::MessageComponent(data)) => (
            InputKind::Control,
            data.custom_id.clone(),
            data.values.clone(),
        ),
        Some(InteractionData::ModalSubmit(modal)) => (
            InputKind::Form,
            modal.custom_id.clone(),
            modal.components.iter().filter_map(typed).collect(),
        ),
        _ => return Vec::new(),
    };
    let member = interaction.member.as_ref();
    let manager = manages_server(member);
    let input = PanelInput {
        interaction: Interaction {
            id: interaction.id.into_nonzero(),
            token: interaction.token.clone(),
        },
        kind,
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
    if let Some(server) = cache.guild(guild)
        && let Some(hash) = server.icon()
    {
        access.icon = Some(format!(
            "https://cdn.discordapp.com/icons/{guild}/{hash}.png?size=128"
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
    application: Arc<Application>,
}

impl PanelPoster {
    pub fn new(client: Arc<Client>, application: Arc<Application>) -> Self {
        Self {
            client,
            application,
        }
    }

    async fn application_id(&self) -> Option<Id<ApplicationMarker>> {
        self.application.id().await
    }

    pub async fn respond(&self, interaction: Interaction, response: PanelResponse) {
        let Some(application_id) = self.application_id().await else {
            return;
        };
        let (kind, data, counted) = match response {
            PanelResponse::Open(panel) => (
                InteractionResponseType::ChannelMessageWithSource,
                panel_data(&panel),
                Some(component_count(&panel)),
            ),
            PanelResponse::Update(panel) => (
                InteractionResponseType::UpdateMessage,
                panel_data(&panel),
                Some(component_count(&panel)),
            ),
            PanelResponse::Form { id, title, fields } => (
                InteractionResponseType::Modal,
                form_data(id, title, fields),
                None,
            ),
        };
        debug!(
            interaction = interaction.id.get(),
            callback = ?kind,
            "answering in a settings panel"
        );
        let response = InteractionResponse {
            kind,
            data: Some(data),
        };
        let result = send_counted(
            &self.client,
            self.client.interaction(application_id).create_response(
                Id::from(interaction.id),
                &interaction.token,
                &response,
            ),
            counted,
        )
        .await;
        if let Err(err) = result {
            warn!(error = %err, "cannot answer in a settings panel");
            telemetry::failed(&err);
        }
    }

    // A member who blocks DMs from server members makes this fail, so the caller falls back.
    pub async fn direct_message(
        &self,
        member: NonZeroU64,
        panel: &Panel,
        below: Option<&str>,
    ) -> bool {
        let counted = component_count(panel) + usize::from(below.is_some());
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
            send_counted(
                &self.client,
                self.client
                    .create_message(channel.id)
                    .flags(MessageFlags::IS_COMPONENTS_V2 | MessageFlags::SUPPRESS_NOTIFICATIONS)
                    .components(&components)
                    .allowed_mentions(Some(&AllowedMentions::default())),
                Some(counted),
            )
            .await?;
            Ok::<_, Box<dyn std::error::Error + Send + Sync>>(())
        }
        .await;
        sent.inspect_err(|err| warn!(error = %err, "cannot send a DM"))
            .is_ok()
    }

    pub async fn reply(&self, channel: NonZeroU64, message: NonZeroU64, panel: &Panel) -> bool {
        let components = components(panel);
        let result = send_counted(
            &self.client,
            self.client
                .create_message(Id::from(channel))
                // twilight checks the components against the flags set before them.
                .flags(MessageFlags::IS_COMPONENTS_V2)
                .components(&components)
                .allowed_mentions(Some(&AllowedMentions::default()))
                .reply(Id::from(message)),
            Some(component_count(panel)),
        )
        .await;
        result
            .inspect_err(|err| {
                warn!(error = %err, "cannot reply with a panel");
                telemetry::failed(err);
            })
            .is_ok()
    }

    pub async fn edit(&self, interaction: &Interaction, panel: &Panel) {
        let Some(application_id) = self.application_id().await else {
            return;
        };
        let components = components(panel);
        let counted = component_count(panel);
        debug!(
            interaction = interaction.id.get(),
            components = counted,
            "editing a settings panel"
        );
        let result = send_counted(
            &self.client,
            self.client
                .interaction(application_id)
                .update_response(&interaction.token)
                .components(Some(&components))
                .allowed_mentions(Some(&AllowedMentions::default())),
            Some(counted),
        )
        .await;
        if let Err(err) = result {
            warn!(error = %err, "cannot edit a settings panel");
            telemetry::failed(&err);
        }
    }
}
