use std::collections::HashMap;
use std::num::NonZeroU64;

use serde_json::{Value, json};
use twilight_cache_inmemory::DefaultInMemoryCache;
use twilight_model::channel::{Channel, Message};
use twilight_model::gateway::payload::incoming::{ChannelCreate, RoleCreate};
use twilight_model::guild::Role;
use twilight_model::id::Id;

use super::message::discord_message;
use super::panel;
use crate::bridge::{Attachment, MentionNames};

const SERVER: u64 = 800;

fn channel(id: u64, server: u64, name: &str) -> Channel {
    serde_json::from_value(json!({
        "id": id.to_string(),
        "guild_id": server.to_string(),
        "type": 0,
        "name": name,
    }))
    .expect("a gateway channel")
}

// A message in the shape that the gateway sends.
fn message(content: &str) -> Message {
    let value: Value = json!({
        "id": "500",
        "channel_id": "42",
        "guild_id": SERVER.to_string(),
        "author": { "id": "7", "username": "alice", "discriminator": "0", "avatar": null },
        "content": content,
        "timestamp": "2026-12-21T00:00:00.000000+00:00",
        "edited_timestamp": null,
        "tts": false,
        "mention_everyone": false,
        "mentions": [],
        "mention_roles": [],
        "attachments": [],
        "embeds": [],
        "pinned": false,
        "type": 0,
    });
    serde_json::from_value(value).expect("a gateway message")
}

#[test]
fn a_message_names_only_the_channel_that_it_mentions() {
    let cache = DefaultInMemoryCache::builder()
        .resource_types(panel::CACHED)
        .build();
    cache.update(&ChannelCreate(channel(42, SERVER, "bridge")));
    cache.update(&ChannelCreate(channel(43, SERVER, "general")));
    cache.update(&ChannelCreate(channel(44, SERVER, "staff")));
    let received = discord_message(message("see <#43> please"), &cache, None, None);
    assert_eq!(
        received.names.channels,
        HashMap::from([(43, "general".to_string())])
    );
}

#[test]
fn a_message_names_no_channel_of_another_server() {
    let cache = DefaultInMemoryCache::builder()
        .resource_types(panel::CACHED)
        .build();
    cache.update(&ChannelCreate(channel(43, SERVER, "general")));
    cache.update(&ChannelCreate(channel(90, 900, "secret")));
    let received = discord_message(message("<#43> <#90>"), &cache, None, None);
    assert_eq!(
        received.names.channels,
        HashMap::from([(43, "general".to_string())])
    );
}

// A cache that keeps what the bot's cache keeps.
fn empty_cache() -> DefaultInMemoryCache {
    DefaultInMemoryCache::builder()
        .resource_types(panel::CACHED)
        .build()
}

// A forward in the shape that the gateway sends: its own content is empty, and the snapshots
// hold the message.
fn forward(snapshots: &[Value]) -> Message {
    let mut value = serde_json::to_value(message("")).expect("a message as JSON");
    value["message_reference"] =
        json!({ "type": 1, "channel_id": "43", "message_id": "400", "guild_id": "900" });
    let filled = snapshots.iter().map(|snapshot| {
        let mut fields = json!({
            "type": 0,
            "content": "",
            "embeds": [],
            "attachments": [],
            "timestamp": "2026-12-20T00:00:00.000000+00:00",
            "edited_timestamp": null,
            "flags": 0,
            "mentions": [],
            "mention_roles": [],
            "components": [],
        });
        for (field, content) in snapshot.as_object().expect("the fields of a snapshot") {
            fields[field] = content.clone();
        }
        json!({ "message": fields })
    });
    value["message_snapshots"] = filled.collect();
    serde_json::from_value(value).expect("a gateway message")
}

fn role(id: u64, name: &str) -> Role {
    serde_json::from_value(json!({
        "id": id.to_string(),
        "name": name,
        "color": 0,
        "colors": { "primary_color": 0, "secondary_color": null, "tertiary_color": null },
        "hoist": false,
        "managed": false,
        "mentionable": true,
        "permissions": "0",
        "position": 1,
        "flags": 0,
    }))
    .expect("a gateway role")
}

#[test]
fn a_forward_holds_the_message_that_it_forwards() {
    let cache = empty_cache();
    cache.update(&ChannelCreate(channel(43, SERVER, "general")));
    for (server, id, name) in [(SERVER, 60, "Raiders"), (900, 61, "Secret")] {
        cache.update(&RoleCreate {
            guild_id: Id::new(server),
            role: role(id, name),
        });
    }
    let received = discord_message(
        forward(&[json!({
            "content": "<@8> <@&60> <@&61> raid in <#43>",
            "attachments": [{
                "id": "300",
                "filename": "cat.png",
                "size": 1000,
                "url": "https://cdn.discordapp.com/attachments/1/2/cat.png",
                "proxy_url": "https://media.discordapp.net/attachments/1/2/cat.png",
                "content_type": "image/png",
            }],
            "sticker_items": [{ "id": "200", "name": "Wave", "format_type": 1 }],
            "mentions": [{
                "id": "8",
                "username": "bob",
                "discriminator": "0",
                "avatar": null,
                "public_flags": 0,
            }],
            "mention_roles": ["60", "61"],
        })]),
        &cache,
        None,
        None,
    );
    assert!(received.forwarded);
    assert_eq!(received.content, "<@8> <@&60> <@&61> raid in <#43>");
    assert_eq!(
        received.attachments,
        [Attachment {
            url: "https://cdn.discordapp.com/attachments/1/2/cat.png".into(),
            content_type: Some("image/png".into()),
        }]
    );
    assert_eq!(received.sticker_names, ["Wave"]);
    assert_eq!(
        received.names,
        MentionNames {
            users: HashMap::from([(8, "bob".to_string())]),
            roles: HashMap::from([(60, "Raiders".to_string())]),
            channels: HashMap::from([(43, "general".to_string())]),
        }
    );
}

#[test]
fn a_forward_with_two_snapshots_holds_the_first() {
    let cache = empty_cache();
    let snapshots = [
        json!({ "content": "first" }),
        json!({ "content": "second" }),
    ];
    let received = discord_message(forward(&snapshots), &cache, None, None);
    assert!(received.forwarded);
    assert_eq!(received.content, "first");
}

#[test]
fn a_message_holds_the_names_of_its_stickers() {
    let cache = empty_cache();
    let mut value = serde_json::to_value(message("look")).expect("a message as JSON");
    value["sticker_items"] = json!([{ "id": "200", "name": "Wave", "format_type": 1 }]);
    let sticker = serde_json::from_value(value).expect("a gateway message");
    let received = discord_message(sticker, &cache, None, None);
    assert_eq!(received.sticker_names, ["Wave"]);
    assert_eq!(received.content, "look");
    assert!(!received.forwarded);
}

// The bridge posts through a webhook of its own, so any other one stays a bot.
#[test]
fn only_the_test_webhook_writes_as_a_member() {
    let cache = DefaultInMemoryCache::builder().build();
    let from_webhook = |webhook: Option<u64>, test_webhook: Option<u64>| {
        let mut message = message("!coinflip");
        message.webhook_id = webhook.map(Id::new);
        message.author.bot = webhook.is_some();
        let test_webhook = test_webhook.and_then(NonZeroU64::new);
        discord_message(message, &cache, None, test_webhook)
            .author
            .bot
    };
    assert!(!from_webhook(Some(70), Some(70)), "the test webhook");
    assert!(from_webhook(Some(71), Some(70)), "another webhook");
    assert!(from_webhook(Some(70), None), "no test webhook is set");
    assert!(!from_webhook(None, Some(70)), "a member");
}

// A relayed line from before the bridge posted only cards has the player in an embed.
#[test]
fn a_reply_to_a_post_of_the_bridge_that_is_no_card_holds_no_text_of_it() {
    let mut target = serde_json::to_value(message("")).expect("a message as JSON");
    target["embeds"] = json!([{ "type": "rich", "author": { "name": "Steve" } }]);
    let mut value = serde_json::to_value(message("hi")).expect("a message as JSON");
    value["referenced_message"] = target;
    let reply = serde_json::from_value(value).expect("a gateway message");
    let received = discord_message(reply, &empty_cache(), Some(Id::new(7)), None);
    let reply_to = received.reply_to.expect("a reply");
    assert_eq!(reply_to.bridge_post.as_deref(), Some(""));
}
