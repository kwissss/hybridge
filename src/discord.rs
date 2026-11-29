use std::num::NonZeroU64;

use tokio::sync::mpsc;
use tracing::{error, warn};
use twilight_cache_inmemory::{DefaultInMemoryCache, ResourceType};
use twilight_gateway::{
    Event as GatewayEvent, EventTypeFlags, Intents, Shard, ShardId, StreamExt as _,
};
use twilight_http::Client;
use twilight_http::request::channel::reaction::RequestReactionType;
use twilight_model::channel::Message;
use twilight_model::channel::message::{AllowedMentions, MessageType};
use twilight_model::guild::PartialMember;
use twilight_model::id::Id;
use twilight_model::user::User;

use crate::bridge::{Attachment, DiscordMessage, DiscordUser, Event, MentionNames, Reply, Side};

pub async fn run_gateway(token: String, events: mpsc::UnboundedSender<Event>) {
    let intents = Intents::GUILDS | Intents::GUILD_MESSAGES | Intents::MESSAGE_CONTENT;
    let mut shard = Shard::new(ShardId::ONE, token, intents);
    let cache = DefaultInMemoryCache::builder()
        .resource_types(ResourceType::CHANNEL | ResourceType::ROLE)
        .build();
    let wanted = EventTypeFlags::READY
        | EventTypeFlags::RESUMED
        | EventTypeFlags::MESSAGE_CREATE
        | EventTypeFlags::GUILD_CREATE
        | EventTypeFlags::GUILD_DELETE
        | EventTypeFlags::CHANNEL_CREATE
        | EventTypeFlags::CHANNEL_UPDATE
        | EventTypeFlags::CHANNEL_DELETE
        | EventTypeFlags::ROLE_CREATE
        | EventTypeFlags::ROLE_UPDATE
        | EventTypeFlags::ROLE_DELETE;
    while let Some(item) = shard.next_event(wanted).await {
        if let Ok(event) = &item {
            cache.update(event);
        }
        let event = match item {
            Ok(GatewayEvent::Ready(_) | GatewayEvent::Resumed) => Event::Connected(Side::Discord),
            Ok(GatewayEvent::GatewayClose(_)) => Event::Disconnected(Side::Discord),
            Ok(GatewayEvent::MessageCreate(message))
                if matches!(message.kind, MessageType::Regular | MessageType::Reply) =>
            {
                Event::DiscordMessage(Box::new(discord_message(message.message, &cache)))
            }
            Ok(_) => continue,
            Err(err) => {
                warn!(error = %err, "Discord gateway error");
                continue;
            }
        };
        if events.send(event).is_err() {
            return;
        }
    }
    error!("the Discord gateway closed for good, check the Discord token");
    let _ = events.send(Event::Disconnected(Side::Discord));
}

fn discord_message(message: Message, cache: &DefaultInMemoryCache) -> DiscordMessage {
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
        content: target.content,
    });
    DiscordMessage {
        id: message.id.into_nonzero(),
        channel: message.channel_id.into_nonzero(),
        author: discord_user(
            &message.author,
            message.member.as_ref(),
            message.webhook_id.is_some(),
        ),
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
    }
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

pub struct Poster {
    client: Client,
}

impl Poster {
    pub fn new(token: String) -> Self {
        Self {
            client: Client::new(token),
        }
    }

    pub async fn post(&self, channel: NonZeroU64, content: &str) {
        // The default allows no pings, so "@everyone" from the game pings nobody.
        let no_pings = AllowedMentions::default();
        let result = self
            .client
            .create_message(Id::new(channel.get()))
            .content(content)
            .allowed_mentions(Some(&no_pings))
            .await;
        if let Err(err) = result {
            warn!(error = %err, "cannot post to the relay channel");
        }
    }

    pub async fn add_reaction(&self, channel: NonZeroU64, message: NonZeroU64, emoji: &str) {
        let emoji = RequestReactionType::Unicode { name: emoji };
        let result = self
            .client
            .create_reaction(Id::from(channel), Id::from(message), &emoji)
            .await;
        if let Err(err) = result {
            warn!(error = %err, "cannot add a reaction");
        }
    }

    pub async fn remove_reaction(&self, channel: NonZeroU64, message: NonZeroU64, emoji: &str) {
        let emoji = RequestReactionType::Unicode { name: emoji };
        let result = self
            .client
            .delete_current_user_reaction(Id::from(channel), Id::from(message), &emoji)
            .await;
        if let Err(err) = result {
            warn!(error = %err, "cannot remove a reaction");
        }
    }
}
