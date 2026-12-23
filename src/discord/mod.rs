pub mod application;
mod card;
mod gateway_close;
mod http;
mod intents;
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
use twilight_gateway::queue::InMemoryQueue;
use twilight_gateway::{
    ConfigBuilder, Event as GatewayEvent, EventTypeFlags, Intents, Shard, ShardId, StreamExt as _,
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
use twilight_model::id::marker::{ChannelMarker, GuildMarker, UserMarker};
use twilight_model::user::User;

use crate::bridge::{
    Attachment, Autocomplete, BridgePost, DiscordMessage, DiscordUser, Event, Interaction,
    MentionNames, MessageRef, PostedEmbed, Press, PressKind, Reply, Side, SlashCommand,
};
use crate::instruments::{Instruments, Queue};
use crate::telemetry::{self, Linked};
use application::Application;
use slash_commands::{arguments, focused};

pub async fn run_gateway(
    token: String,
    client: Arc<Client>,
    application: Arc<Application>,
    events: mpsc::Sender<Event>,
    priority: Linked<Event>,
    instruments: Instruments,
) {
    // Both logins share the queue, which keeps Discord's pause between two of them.
    let queue = InMemoryQueue::default();
    let shard_with = |intents| {
        let config = ConfigBuilder::new(token.clone(), intents).queue(queue.clone());
        Shard::with_config(ShardId::ONE, config.build())
    };
    let mut intents = intents::login_intents(&client).await;
    let mut shard = shard_with(intents);
    let cache = DefaultInMemoryCache::builder()
        .resource_types(panel::CACHED)
        .build();
    // Discord sends MEMBER_UPDATE for the bot's own member without the GUILD_MEMBERS intent.
    // It and GUILD_UPDATE keep the cache behind the bot's access current.
    let wanted = EventTypeFlags::READY
        | EventTypeFlags::RESUMED
        | EventTypeFlags::MESSAGE_CREATE
        | EventTypeFlags::MESSAGE_DELETE
        | EventTypeFlags::MESSAGE_DELETE_BULK
        | EventTypeFlags::GUILD_CREATE
        | EventTypeFlags::GUILD_UPDATE
        | EventTypeFlags::GUILD_DELETE
        | EventTypeFlags::MEMBER_ADD
        | EventTypeFlags::MEMBER_UPDATE
        | EventTypeFlags::CHANNEL_CREATE
        | EventTypeFlags::CHANNEL_UPDATE
        | EventTypeFlags::CHANNEL_DELETE
        | EventTypeFlags::ROLE_CREATE
        | EventTypeFlags::ROLE_UPDATE
        | EventTypeFlags::ROLE_DELETE
        | EventTypeFlags::INTERACTION_CREATE;
    let mut own_id = None;
    let mut last_close = None;
    loop {
        let Some(item) = shard.next_event(wanted).await else {
            let Some(fewer) = intents::after_close(intents, last_close.as_ref()) else {
                break;
            };
            intents = fewer;
            shard = shard_with(intents);
            continue;
        };
        // The member stays out of the cache, which needs only the bot's own member.
        if let Ok(GatewayEvent::MemberAdd(joined)) = &item {
            let _ = priority.send(Event::JoinedServer {
                server: joined.guild_id.into_nonzero(),
                member: joined.user.id.into_nonzero(),
            });
            continue;
        }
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
                application.seed(ready.application.id);
                panel::forget_missing_servers(&cache, &ready);
                let servers = ready.guilds.iter().map(|guild| guild.id.into_nonzero());
                let _ = priority.send(Event::Servers(servers.collect()));
                let members = intents.contains(Intents::GUILD_MEMBERS);
                let _ = priority.send(Event::MembersIntent(members));
                let _ = priority.send(Event::Connected(Side::Discord));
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
            Ok(GatewayEvent::InteractionCreate(interaction))
                if interaction.kind == InteractionType::ApplicationCommand =>
            {
                let Some(command) = slash_command(&interaction) else {
                    continue;
                };
                if let Some(access) = panel::access_event(&interaction, &cache, own_id) {
                    let _ = priority.send(access);
                }
                Event::SlashCommand(command)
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
            Ok(GatewayEvent::InteractionCreate(interaction)) => {
                let Some(press) = press(&interaction) else {
                    continue;
                };
                if let Some(access) = panel::access_event(&interaction, &cache, own_id) {
                    let _ = priority.send(access);
                }
                Event::Press(press)
            }
            Ok(GatewayEvent::Resumed) => {
                let _ = priority.send(Event::Connected(Side::Discord));
                continue;
            }
            Ok(GatewayEvent::GatewayClose(frame)) => {
                let (code, reason) = frame
                    .as_ref()
                    .map_or((None, None), |f| (Some(f.code), Some(&f.reason)));
                info!(?code, ?reason, "Discord closed the gateway connection");
                last_close = frame;
                let _ = priority.send(Event::Disconnected(Side::Discord));
                continue;
            }
            Ok(GatewayEvent::MessageCreate(message))
                if matches!(message.kind, MessageType::Regular | MessageType::Reply) =>
            {
                Event::DiscordMessage(Box::new(discord_message(message.message, &cache, own_id)))
            }
            Ok(GatewayEvent::MessageCreate(message)) => Event::OtherMessage(MessageRef {
                channel: message.channel_id.into_nonzero(),
                message: message.id.into_nonzero(),
            }),
            Ok(GatewayEvent::MessageDelete(deleted)) => {
                Event::MessagesDeleted(vec![deleted.id.into_nonzero()])
            }
            Ok(GatewayEvent::MessageDeleteBulk(deleted)) => {
                Event::MessagesDeleted(deleted.ids.into_iter().map(Id::into_nonzero).collect())
            }
            Ok(_) => continue,
            Err(err) => {
                telemetry::log_error!(warn, err, "Discord gateway error");
                continue;
            }
        };
        forward(&events, event, &instruments);
    }
    error!("{}", gateway_close::fatal_close(last_close.as_ref()));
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
fn forward(events: &mpsc::Sender<Event>, event: Event, instruments: &Instruments) {
    if let Err(TrySendError::Full(event)) = events.try_send(event) {
        instruments.dropped(Queue::CoreEvents);
        let event = crate::instruments::event_name(&event);
        warn!(
            event,
            "the core's queue is full, so a Discord event is lost"
        );
    }
}

pub(super) fn discord_message(
    mut message: Message,
    cache: &DefaultInMemoryCache,
    own_id: Option<Id<UserMarker>>,
) -> DiscordMessage {
    // Discord leaves a forward's own content empty and sends one snapshot with it.
    let snapshot = (message.content.is_empty())
        .then(|| message.message_snapshots.into_iter().next())
        .flatten();
    let forwarded = snapshot.is_some();
    if let Some(snapshot) = snapshot {
        let original = snapshot.message;
        message.content = original.content;
        message.attachments = original.attachments;
        message.sticker_items = original.sticker_items;
        message.mentions = original.mentions;
        message.mention_roles = original.mention_roles;
    }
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
        // A forward can come from another server.
        if Some(role.guild_id()) != message.guild_id {
            return None;
        }
        Some((id.get(), role.resource().name.clone()))
    });
    // A message lists no channel mentions, so the names come from the <#id> tokens.
    let channels = message.content.split("<#").skip(1).filter_map(|rest| {
        let id = Id::<ChannelMarker>::new_checked(rest.split_once('>')?.0.parse().ok()?)?;
        let channel = cache.channel(id)?;
        if channel.guild_id != message.guild_id {
            return None;
        }
        Some((id.get(), channel.name.clone()?))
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
        forwarded,
        reply_to,
        sticker_names: message
            .sticker_items
            .into_iter()
            .map(|sticker| sticker.name)
            .collect(),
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

pub(crate) fn slash_command(interaction: &DiscordInteraction) -> Option<SlashCommand> {
    let (Some(InteractionData::ApplicationCommand(data)), Some(user), Some(channel)) = (
        &interaction.data,
        interaction.author(),
        interaction.channel.as_ref(),
    ) else {
        return None;
    };
    Some(SlashCommand {
        interaction: Interaction {
            id: interaction.id.into_nonzero(),
            token: interaction.token.clone(),
        },
        name: data.name.clone(),
        arguments: arguments(&data.name, &data.options),
        channel: channel.id.into_nonzero(),
        user: user.id.into_nonzero(),
        author: discord_user(user, interaction.member.as_ref(), false),
        roles: guild_member_roles(interaction.member.as_ref()),
        manager: panel::manages_server(interaction.member.as_ref()),
        server: interaction.guild_id.map(Id::into_nonzero),
    })
}

pub(crate) fn press(interaction: &DiscordInteraction) -> Option<Press> {
    let user = interaction.author()?;
    let (kind, control, values, bots) = match &interaction.data {
        Some(InteractionData::MessageComponent(data)) => (
            PressKind::Control,
            data.custom_id.clone(),
            data.values.clone(),
            (data.resolved.iter())
                .flat_map(|resolved| resolved.users.values())
                .filter(|user| user.bot)
                .map(|user| user.id.into_nonzero())
                .collect(),
        ),
        Some(InteractionData::ModalSubmit(data)) => (
            PressKind::Form,
            data.custom_id.clone(),
            data.components.iter().filter_map(typed_text).collect(),
            Vec::new(),
        ),
        _ => return None,
    };
    let member = interaction.member.as_ref();
    Some(Press {
        interaction: Interaction {
            id: interaction.id.into_nonzero(),
            token: interaction.token.clone(),
        },
        kind,
        control,
        message: (interaction.message.as_ref()).map(|message| MessageRef {
            channel: message.channel_id.into_nonzero(),
            message: message.id.into_nonzero(),
        }),
        values,
        bots,
        user: user.id.into_nonzero(),
        name: discord_user(user, member, false).display_name,
        avatar: avatar(user),
        roles: guild_member_roles(member),
        manager: panel::manages_server(member),
        server: interaction.guild_id.map(Id::into_nonzero),
    })
}

// Discord's own picture for a member without an avatar comes from the ID, or from the
// discriminator of an account that still has one.
pub(super) fn avatar(user: &User) -> String {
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

#[cfg(test)]
mod interaction_tests;
#[cfg(test)]
mod members_tests;
#[cfg(test)]
mod message_tests;
#[cfg(test)]
mod render_tests;
#[cfg(test)]
mod role_sync_tests;
