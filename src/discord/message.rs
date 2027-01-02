use std::num::NonZeroU64;
use std::time::Duration;

use twilight_cache_inmemory::DefaultInMemoryCache;
use twilight_model::channel::message::MessageFlags;
use twilight_model::channel::message::component::Component;
use twilight_model::channel::{Attachment as File, Message};
use twilight_model::id::Id;
use twilight_model::id::marker::{ChannelMarker, UserMarker};

use super::{discord_user, guild_member_roles};
use crate::bridge::{Attachment, DiscordMessage, DiscordUser, MentionNames, Reply, VoiceMessage};

pub(super) fn discord_message(
    mut message: Message,
    cache: &DefaultInMemoryCache,
    own_id: Option<Id<UserMarker>>,
    test_webhook: Option<NonZeroU64>,
    resuming: bool,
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
        message.flags = original.flags;
        message.sticker_items = original.sticker_items;
        message.mentions = original.mentions;
        message.mention_roles = original.mention_roles;
    }
    // Any audio or video file can have a length, so only the flag marks a voice message.
    let voice_message = message
        .flags
        .is_some_and(|flags| flags.contains(MessageFlags::IS_VOICE_MESSAGE))
        .then(|| voice_message(&std::mem::take(&mut message.attachments)));
    let webhook = message.webhook_id.map(Id::into_nonzero);
    let from_test_webhook = webhook.is_some() && webhook == test_webhook;
    let users = message.mentions.iter().map(|mention| {
        let nick = mention
            .member
            .as_ref()
            .and_then(|member| member.nick.clone());
        // A mention has no display name, so it comes from the cache.
        let display_name = || cache.user(mention.id)?.global_name.clone();
        let name = nick.or_else(display_name);
        (
            mention.id.get(),
            name.unwrap_or_else(|| mention.name.clone()),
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
        user: target.author.id.into_nonzero(),
        bridge_post: (Some(target.author.id) == own_id)
            .then(|| first_text(&target.components).unwrap_or_default()),
        message: target.id.into_nonzero(),
    });
    let author = discord_user(&message.author, message.member.as_ref(), webhook.is_some());
    DiscordMessage {
        id: message.id.into_nonzero(),
        channel: message.channel_id.into_nonzero(),
        user: message.author.id.into_nonzero(),
        author: DiscordUser {
            bot: author.bot && !from_test_webhook,
            ..author
        },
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
        voice_message,
        poll: (message.poll).map(|poll| poll.question.text.unwrap_or_default()),
        names,
        server: message.guild_id.map(Id::into_nonzero),
        resent: resuming,
    }
}

fn voice_message(files: &[File]) -> VoiceMessage {
    let seconds = files.first().and_then(|file| file.duration_secs);
    VoiceMessage {
        length: seconds.and_then(|seconds| Duration::try_from_secs_f64(seconds).ok()),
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
