use std::num::NonZeroU64;
use std::sync::Arc;

use tracing::debug;
use twilight_cache_inmemory::{DefaultInMemoryCache, ResourceType};
use twilight_model::application::interaction::Interaction as DiscordInteraction;
use twilight_model::channel::message::{AllowedMentions, MessageFlags};
use twilight_model::gateway::payload::incoming::{GuildDelete, Ready};
use twilight_model::guild::{PartialMember, Permissions};
use twilight_model::http::interaction::{
    InteractionResponse, InteractionResponseData, InteractionResponseType,
};
use twilight_model::id::Id;
use twilight_model::id::marker::{GuildMarker, UserMarker};

use super::application::Application;
use super::http::{CurrentClient, read_answer_counted, send_counted};
use super::panel_components::{components, form_data, panel_data, text};
use super::post::{open_dm, outcome};
use crate::bridge::{
    BotAccess, ChannelPermission, Event, Interaction, Panel, PanelResponse, PostOutcome,
    component_count,
};
use crate::telemetry;

// The bot's access needs its own member and roles, the panel needs the server's icon, and the
// bot reach needs the server's owner. A mention in a message needs the display name of its user.
pub const CACHED: ResourceType = ResourceType::CHANNEL
    .union(ResourceType::ROLE)
    .union(ResourceType::MEMBER)
    .union(ResourceType::USER)
    .union(ResourceType::GUILD);

// Discord's Manage Server permission makes a member an admin of the bridge.
pub fn manages_server(member: Option<&PartialMember>) -> bool {
    member
        .and_then(|member| member.permissions)
        .is_some_and(|permissions| {
            permissions.intersects(Permissions::MANAGE_GUILD | Permissions::ADMINISTRATOR)
        })
}

// The bot's access in the server of a slash command or a press goes first, so the core's answer,
// such as a panel's warnings, is current. After a Ready, the cache keeps a server without its
// channels until Discord sends them, or during an outage, and an access without the channels
// would count them all as deleted.
pub fn access_event(
    interaction: &DiscordInteraction,
    cache: &DefaultInMemoryCache,
    own_id: Option<Id<UserMarker>>,
) -> Option<Event> {
    let server = interaction.guild_id?;
    if cache.guild(server)?.unavailable() == Some(true) {
        return None;
    }
    Some(Event::BotAccess {
        server: server.into_nonzero(),
        access: bot_access(server, interaction, cache, own_id),
    })
}

// A Ready lists every server that the bot is in, and the cache keeps the others. A press from a
// server that removed the bot while the gateway was down would send its old access.
pub fn forget_missing_servers(cache: &DefaultInMemoryCache, ready: &Ready) {
    let missing: Vec<Id<GuildMarker>> = (cache.iter().guilds())
        .map(|server| *server.key())
        .filter(|id| !ready.guilds.iter().any(|listed| listed.id == *id))
        .collect();
    for id in missing {
        cache.update(&GuildDelete {
            id,
            unavailable: None,
        });
    }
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

const CHANNEL_PERMISSIONS: [(ChannelPermission, Permissions); 4] = [
    (
        ChannelPermission::ManageWebhooks,
        Permissions::MANAGE_WEBHOOKS,
    ),
    (ChannelPermission::AddReactions, Permissions::ADD_REACTIONS),
    (
        ChannelPermission::ReadMessageHistory,
        Permissions::READ_MESSAGE_HISTORY,
    ),
    (ChannelPermission::AttachFiles, Permissions::ATTACH_FILES),
];

fn granted(permissions: Permissions, wanted: Permissions) -> bool {
    permissions.intersects(Permissions::ADMINISTRATOR | wanted)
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
    if let Some(server) = cache.guild(guild) {
        access.owner = Some(server.owner_id().into_nonzero());
        if let Some(hash) = server.icon() {
            access.icon = Some(format!(
                "https://cdn.discordapp.com/icons/{guild}/{hash}.png?size=128"
            ));
        }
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
            for (permission, flag) in CHANNEL_PERMISSIONS {
                access.channel_permissions.insert(
                    (channel.into_nonzero(), permission),
                    permissions.contains(flag),
                );
            }
        }
    }
    access
}

pub enum Dm {
    Sent,
    Refused,
    Failed,
}

// Panels need no heads, so they get a poster of their own.
pub struct PanelPoster {
    client: Arc<CurrentClient>,
    application: Arc<Application>,
}

impl PanelPoster {
    pub fn new(client: Arc<CurrentClient>, application: Arc<Application>) -> Self {
        Self {
            client,
            application,
        }
    }

    pub async fn respond(&self, interaction: Interaction, response: PanelResponse) {
        let Some(application_id) = self.application.id().await else {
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
            PanelResponse::Private(panel) => (
                InteractionResponseType::ChannelMessageWithSource,
                InteractionResponseData {
                    flags: Some(MessageFlags::IS_COMPONENTS_V2 | MessageFlags::EPHEMERAL),
                    ..panel_data(&panel)
                },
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
            telemetry::warn_failed!(err, "cannot answer in a settings panel");
        }
    }

    // A member who blocks DMs from server members makes Discord refuse this, so the caller falls
    // back.
    pub async fn direct_message(
        &self,
        member: NonZeroU64,
        panel: &Panel,
        below: Option<&str>,
    ) -> Dm {
        let counted = component_count(panel) + usize::from(below.is_some());
        let mut components = components(panel);
        components.extend(below.map(text));
        let sent = async {
            let channel = open_dm(&self.client, member).await?;
            // One try, because Discord may have taken a notice whose answer was lost, and another
            // try would show it twice. A notice that reached no one goes out again with the
            // member's next message, unless the bridge stops first.
            send_counted(
                &self.client,
                self.client
                    .create_message(channel)
                    .flags(MessageFlags::IS_COMPONENTS_V2 | MessageFlags::SUPPRESS_NOTIFICATIONS)
                    .components(&components)
                    .allowed_mentions(Some(&AllowedMentions::default())),
                Some(counted),
            )
            .await
        }
        .await;
        match sent {
            Ok(()) => Dm::Sent,
            Err(err) if err.status() == Some(403) => {
                telemetry::log_error!(
                    info,
                    err,
                    "Discord refuses a DM to a member, so the notice goes to the channel"
                );
                Dm::Refused
            }
            Err(err) => {
                telemetry::warn_failed!(err, "cannot send a DM");
                Dm::Failed
            }
        }
    }

    // Only `member` gets a ping, where the panel mentions them.
    pub async fn reply(
        &self,
        member: NonZeroU64,
        channel: NonZeroU64,
        message: Option<NonZeroU64>,
        panel: &Panel,
    ) -> PostOutcome {
        let components = components(panel);
        let mentions = AllowedMentions {
            users: vec![Id::from(member)],
            ..AllowedMentions::default()
        };
        let mut request = self
            .client
            .create_message(Id::from(channel))
            // twilight checks the components against the flags set before them.
            .flags(MessageFlags::IS_COMPONENTS_V2)
            .components(&components)
            .allowed_mentions(Some(&mentions));
        if let Some(message) = message {
            request = request.reply(Id::from(message));
        }
        // One try, for the reason in `direct_message`.
        let sent = read_answer_counted(&self.client, request, Some(component_count(panel))).await;
        let sent = sent.map(|message| message.id);
        outcome(channel, sent, "cannot reply with a link notice")
    }

    pub async fn edit(&self, interaction: &Interaction, panel: &Panel) {
        let Some(application_id) = self.application.id().await else {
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
            telemetry::warn_failed!(err, "cannot edit a settings panel");
        }
    }
}
