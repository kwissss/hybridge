pub mod application;
mod card;
mod http;
pub mod members;
pub mod panel;
mod panel_components;
pub mod post;
mod responses;
mod retries;
pub mod role_sync;
mod slash_commands;
mod webhook;

use std::num::NonZeroU64;
use std::sync::Arc;

use tokio::sync::mpsc;
use tokio::sync::mpsc::error::TrySendError;
use tracing::{debug, error, info, warn};
use twilight_cache_inmemory::DefaultInMemoryCache;
use twilight_gateway::{
    Event as GatewayEvent, EventTypeFlags, Intents, Shard, ShardId, StreamExt as _,
};
use twilight_http::Client;
use twilight_model::application::interaction::modal::ModalInteractionComponent;
use twilight_model::application::interaction::{
    Interaction as DiscordInteraction, InteractionData, InteractionType,
};
use twilight_model::channel::Message;
use twilight_model::channel::message::component::Component;
use twilight_model::channel::message::{MessageFlags, MessageType};
use twilight_model::guild::PartialMember;
use twilight_model::id::Id;
use twilight_model::id::marker::{GuildMarker, UserMarker};
use twilight_model::user::User;

use crate::bridge::{
    Attachment, Autocomplete, BridgePost, ButtonPress, DiscordMessage, DiscordUser, Event,
    Interaction, MentionNames, ModalSubmit, PostedEmbed, Reply, Side, SlashCommand,
};
use crate::spans::Fields;
use slash_commands::{arguments, focused, register_commands};

pub async fn run_gateway(
    token: String,
    client: Arc<Client>,
    events: mpsc::Sender<Event>,
    priority: mpsc::UnboundedSender<Event>,
) {
    let intents = Intents::GUILDS | Intents::GUILD_MESSAGES | Intents::MESSAGE_CONTENT;
    let mut shard = Shard::new(ShardId::ONE, token, intents);
    let cache = DefaultInMemoryCache::builder()
        .resource_types(panel::CACHED)
        .build();
    // Discord sends MEMBER_UPDATE for the bot's own member without the GUILD_MEMBERS intent.
    // It and GUILD_UPDATE keep the cache behind the bot's access current.
    let wanted = EventTypeFlags::READY
        | EventTypeFlags::RESUMED
        | EventTypeFlags::MESSAGE_CREATE
        | EventTypeFlags::GUILD_CREATE
        | EventTypeFlags::GUILD_UPDATE
        | EventTypeFlags::GUILD_DELETE
        | EventTypeFlags::MEMBER_UPDATE
        | EventTypeFlags::CHANNEL_CREATE
        | EventTypeFlags::CHANNEL_UPDATE
        | EventTypeFlags::CHANNEL_DELETE
        | EventTypeFlags::ROLE_CREATE
        | EventTypeFlags::ROLE_UPDATE
        | EventTypeFlags::ROLE_DELETE
        | EventTypeFlags::INTERACTION_CREATE;
    let mut own_id = None;
    let mut application_id = None;
    while let Some(item) = shard.next_event(wanted).await {
        if let Ok(GatewayEvent::InteractionCreate(interaction)) = &item {
            log_interaction(interaction);
        }
        if let Ok(event) = &item {
            cache.update(event);
            // A disabled feature starts once the bot gets its permission, without a panel.
            if let Some(bot) = own_id
                && let Some(guild) = access_changed(event, bot)
                && let Some(access) = panel::server_access(guild, &cache, bot)
            {
                let server = guild.into_nonzero();
                let _ = priority.send(Event::BotAccess { server, access });
            }
        }
        let event = match item {
            Ok(GatewayEvent::Ready(ready)) => {
                own_id = Some(ready.user.id);
                application_id = Some(ready.application.id);
                let _ = priority.send(Event::Connected(Side::Discord));
                continue;
            }
            // Commands for one server appear at once, unlike global commands. The shard must
            // keep polling to hold its connection, so the call runs in its own task.
            Ok(GatewayEvent::GuildCreate(server)) => {
                if let Some(application_id) = application_id {
                    let (client, server) = (client.clone(), server.id());
                    tokio::spawn(async move {
                        register_commands(&client, application_id, server).await;
                    });
                }
                continue;
            }
            // A server that an outage makes unavailable is still the bot's.
            Ok(GatewayEvent::GuildDelete(server)) => {
                if server.unavailable != Some(true) {
                    info!(server = server.id.get(), "the bot left a Discord server");
                    let _ = priority.send(Event::RemovedFromServer(server.id.into_nonzero()));
                }
                continue;
            }
            Ok(GatewayEvent::InteractionCreate(interaction)) if panel::is_panel(&interaction) => {
                for event in panel::events(&interaction, &cache, own_id) {
                    forward(&events, event);
                }
                continue;
            }
            Ok(GatewayEvent::InteractionCreate(interaction))
                if interaction.kind == InteractionType::ApplicationCommand =>
            {
                let interaction = interaction.0;
                let (Some(InteractionData::ApplicationCommand(data)), Some(user), Some(channel)) = (
                    &interaction.data,
                    interaction.author(),
                    interaction.channel.as_ref(),
                ) else {
                    continue;
                };
                let arguments = arguments(&data.name, &data.options);
                Event::SlashCommand(SlashCommand {
                    interaction: Interaction {
                        id: interaction.id.into_nonzero(),
                        token: interaction.token.clone(),
                    },
                    name: data.name.clone(),
                    arguments,
                    channel: channel.id.into_nonzero(),
                    user: user.id.into_nonzero(),
                    author: discord_user(user, interaction.member.as_ref(), false),
                    roles: guild_member_roles(interaction.member.as_ref()),
                    server: interaction.guild_id.map(Id::into_nonzero),
                })
            }
            Ok(GatewayEvent::InteractionCreate(interaction))
                if interaction.kind == InteractionType::ApplicationCommandAutocomplete =>
            {
                let interaction = interaction.0;
                let Some(InteractionData::ApplicationCommand(data)) = &interaction.data else {
                    continue;
                };
                let Some((option, typed)) = focused(&data.options) else {
                    continue;
                };
                Event::Autocomplete(Autocomplete {
                    interaction: Interaction {
                        id: interaction.id.into_nonzero(),
                        token: interaction.token.clone(),
                    },
                    command: data.name.clone(),
                    option,
                    typed,
                    server: interaction.guild_id.map(Id::into_nonzero),
                })
            }
            Ok(GatewayEvent::InteractionCreate(interaction))
                if interaction.kind == InteractionType::MessageComponent =>
            {
                let interaction = interaction.0;
                let (Some(InteractionData::MessageComponent(data)), Some(user)) =
                    (&interaction.data, interaction.author())
                else {
                    continue;
                };
                Event::ButtonPress(ButtonPress {
                    interaction: Interaction {
                        id: interaction.id.into_nonzero(),
                        token: interaction.token.clone(),
                    },
                    button: data.custom_id.clone(),
                    user: user.id.into_nonzero(),
                    author: discord_user(user, interaction.member.as_ref(), false),
                    roles: guild_member_roles(interaction.member.as_ref()),
                    manager: panel::manages_server(interaction.member.as_ref()),
                    server: interaction.guild_id.map(Id::into_nonzero),
                })
            }
            Ok(GatewayEvent::InteractionCreate(interaction))
                if interaction.kind == InteractionType::ModalSubmit =>
            {
                let interaction = interaction.0;
                let (Some(InteractionData::ModalSubmit(data)), Some(user)) =
                    (&interaction.data, interaction.author())
                else {
                    continue;
                };
                Event::ModalSubmit(ModalSubmit {
                    interaction: Interaction {
                        id: interaction.id.into_nonzero(),
                        token: interaction.token.clone(),
                    },
                    modal: data.custom_id.clone(),
                    values: data.components.iter().filter_map(typed_text).collect(),
                    user: user.id.into_nonzero(),
                    author: discord_user(user, interaction.member.as_ref(), false),
                    roles: guild_member_roles(interaction.member.as_ref()),
                })
            }
            Ok(GatewayEvent::Resumed) => {
                let _ = priority.send(Event::Connected(Side::Discord));
                continue;
            }
            Ok(GatewayEvent::GatewayClose(frame)) => {
                let (code, reason) = frame.map_or((None, None), |f| (Some(f.code), Some(f.reason)));
                info!(?code, ?reason, "Discord closed the gateway connection");
                let _ = priority.send(Event::Disconnected(Side::Discord));
                continue;
            }
            Ok(GatewayEvent::MessageCreate(message))
                if matches!(message.kind, MessageType::Regular | MessageType::Reply) =>
            {
                Event::DiscordMessage(Box::new(discord_message(message.message, &cache, own_id)))
            }
            Ok(_) => continue,
            Err(err) => {
                warn!(error = %err, "Discord gateway error");
                continue;
            }
        };
        forward(&events, event);
    }
    error!("the Discord gateway closed for good, check the Discord token");
    let _ = priority.send(Event::Disconnected(Side::Discord));
    // A restart would meet the same refusal, such as a wrong token, so the process stays up
    // and keeps the rest of the bridge running.
    std::future::pending::<()>().await;
}

// A line for each interaction that arrives, so that one without an answer shows in the log. The
// token stays out, because it can answer the interaction.
fn log_interaction(interaction: &DiscordInteraction) {
    let control = match &interaction.data {
        Some(InteractionData::ApplicationCommand(data)) => data.name.as_str(),
        Some(InteractionData::MessageComponent(data)) => data.custom_id.as_str(),
        Some(InteractionData::ModalSubmit(data)) => data.custom_id.as_str(),
        _ => "",
    };
    debug!(
        kind = interaction.kind.kind(),
        id = interaction.id.get(),
        control,
        "Discord interaction"
    );
}

// The ID is text, because a trace viewer in a browser rounds a number above 2^53. A panel input
// does not say whether it came from a button, a menu, or a form, so only the one from /config,
// whose control the adapter writes as open:{area}, gets a kind.
pub fn interaction_fields(event: &Event, fields: &mut Fields) {
    let (interaction, kind, control) = match event {
        Event::SlashCommand(command) => (
            &command.interaction,
            Some(InteractionType::ApplicationCommand),
            command.name.as_str(),
        ),
        Event::Autocomplete(autocomplete) => (
            &autocomplete.interaction,
            Some(InteractionType::ApplicationCommandAutocomplete),
            autocomplete.command.as_str(),
        ),
        Event::ButtonPress(press) => (
            &press.interaction,
            Some(InteractionType::MessageComponent),
            press.button.as_str(),
        ),
        Event::ModalSubmit(submit) => (
            &submit.interaction,
            Some(InteractionType::ModalSubmit),
            submit.modal.as_str(),
        ),
        Event::PanelInput(input) => (
            &input.interaction,
            input
                .control
                .starts_with("open:")
                .then_some(InteractionType::ApplicationCommand),
            input.control.as_str(),
        ),
        _ => return,
    };
    fields.push((
        "hybridge.discord.interaction.id",
        interaction.id.to_string(),
    ));
    if let Some(kind) = kind {
        fields.push(("hybridge.discord.interaction.kind", kind.kind().into()));
    }
    fields.push(("hybridge.discord.interaction.control", control.into()));
}

// The server whose change can change what the bot may do there.
fn access_changed(event: &GatewayEvent, bot: Id<UserMarker>) -> Option<Id<GuildMarker>> {
    match event {
        GatewayEvent::GuildCreate(guild) => Some(guild.id()),
        GatewayEvent::GuildUpdate(guild) => Some(guild.id),
        GatewayEvent::MemberUpdate(member) if member.user.id == bot => Some(member.guild_id),
        GatewayEvent::ChannelCreate(channel) => channel.guild_id,
        GatewayEvent::ChannelUpdate(channel) => channel.guild_id,
        GatewayEvent::ChannelDelete(channel) => channel.guild_id,
        GatewayEvent::RoleCreate(role) => Some(role.guild_id),
        GatewayEvent::RoleUpdate(role) => Some(role.guild_id),
        GatewayEvent::RoleDelete(role) => Some(role.guild_id),
        _ => None,
    }
}

// twilight's shard sends its heartbeats only while it is polled, so the shard loop never
// waits for room. A member can send a lost message or interaction again.
fn forward(events: &mpsc::Sender<Event>, event: Event) {
    if let Err(TrySendError::Full(event)) = events.try_send(event) {
        let event = crate::instruments::event_name(&event);
        warn!(
            event,
            "the core's queue is full, so a Discord event is lost"
        );
    }
}

fn discord_message(
    message: Message,
    cache: &DefaultInMemoryCache,
    own_id: Option<Id<UserMarker>>,
) -> DiscordMessage {
    let users = message.mentions.iter().map(|mention| {
        let nick = mention
            .member
            .as_ref()
            .and_then(|member| member.nick.clone());
        (
            mention.id.get(),
            nick.unwrap_or_else(|| mention.name.clone()),
        )
    });
    let roles = message.mention_roles.iter().filter_map(|&id| {
        let role = cache.role(id)?;
        Some((id.get(), role.resource().name.clone()))
    });
    // A message lists no channel mentions, so every channel of the server gets a name.
    let channel_ids = message
        .guild_id
        .and_then(|guild| cache.guild_channels(guild))
        .map(|ids| ids.iter().copied().collect::<Vec<_>>())
        .unwrap_or_default();
    let channels = channel_ids.into_iter().filter_map(|id| {
        let name = cache.channel(id)?.name.clone()?;
        Some((id.get(), name))
    });
    let names = MentionNames {
        users: users.collect(),
        roles: roles.collect(),
        channels: channels.collect(),
    };
    let reply_to = message.referenced_message.map(|target| Reply {
        author: discord_user(
            &target.author,
            target.member.as_ref(),
            target.webhook_id.is_some(),
        ),
        bridge_post: (Some(target.author.id) == own_id).then(|| {
            let card = target
                .flags
                .is_some_and(|flags| flags.contains(MessageFlags::IS_COMPONENTS_V2));
            if card {
                return BridgePost::Card(first_text(&target.components).unwrap_or_default());
            }
            let embeds = target.embeds.iter();
            let authors = embeds.filter_map(|embed| embed.author.as_ref());
            BridgePost::Embeds(
                authors
                    .map(|author| PostedEmbed {
                        author: author.name.clone(),
                        icon_url: author.icon_url.clone(),
                    })
                    .collect(),
            )
        }),
        message: target.id.into_nonzero(),
    });
    DiscordMessage {
        id: message.id.into_nonzero(),
        channel: message.channel_id.into_nonzero(),
        user: message.author.id.into_nonzero(),
        author: discord_user(
            &message.author,
            message.member.as_ref(),
            message.webhook_id.is_some(),
        ),
        roles: guild_member_roles(message.member.as_ref()),
        content: message.content,
        reply_to,
        sticker: !message.sticker_items.is_empty(),
        attachments: message
            .attachments
            .into_iter()
            .map(|attachment| Attachment {
                url: attachment.url,
                content_type: attachment.content_type,
            })
            .collect(),
        names,
        server: message.guild_id.map(Id::into_nonzero),
    }
}

fn first_text(components: &[Component]) -> Option<String> {
    components.iter().find_map(|component| match component {
        Component::Container(container) => first_text(&container.components),
        Component::Section(section) => first_text(&section.components),
        Component::TextDisplay(text) => Some(text.content.clone()),
        _ => None,
    })
}

fn typed_text(component: &ModalInteractionComponent) -> Option<String> {
    match component {
        ModalInteractionComponent::TextInput(input) => Some(input.value.clone()),
        ModalInteractionComponent::Label(label) => typed_text(&label.component),
        ModalInteractionComponent::ActionRow(row) => row.components.iter().find_map(typed_text),
        _ => None,
    }
}

fn guild_member_roles(member: Option<&PartialMember>) -> Vec<NonZeroU64> {
    member
        .map(|member| {
            member
                .roles
                .iter()
                .map(|role| role.into_nonzero())
                .collect()
        })
        .unwrap_or_default()
}

fn discord_user(user: &User, member: Option<&PartialMember>, webhook: bool) -> DiscordUser {
    let display_name = member
        .and_then(|member| member.nick.clone())
        .or_else(|| user.global_name.clone())
        .unwrap_or_else(|| user.name.clone());
    DiscordUser {
        display_name,
        username: user.name.clone(),
        bot: user.bot || webhook,
    }
}
