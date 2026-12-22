use std::collections::HashMap;

use serde_json::{Value, json};
use twilight_cache_inmemory::DefaultInMemoryCache;
use twilight_model::channel::{Channel, Message};
use twilight_model::gateway::payload::incoming::{ChannelCreate, RoleCreate};
use twilight_model::guild::Role;
use twilight_model::id::Id;

use super::{discord_message, panel, panel_components, post};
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
    let received = discord_message(message("see <#43> please"), &cache, None);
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
    let received = discord_message(message("<#43> <#90>"), &cache, None);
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
    let received = discord_message(forward(&snapshots), &cache, None);
    assert!(received.forwarded);
    assert_eq!(received.content, "first");
}

#[test]
fn a_message_holds_the_names_of_its_stickers() {
    let cache = empty_cache();
    let mut value = serde_json::to_value(message("look")).expect("a message as JSON");
    value["sticker_items"] = json!([{ "id": "200", "name": "Wave", "format_type": 1 }]);
    let sticker = serde_json::from_value(value).expect("a gateway message");
    let received = discord_message(sticker, &cache, None);
    assert_eq!(received.sticker_names, ["Wave"]);
    assert_eq!(received.content, "look");
    assert!(!received.forwarded);
}

#[test]
fn the_newest_message_has_a_text_only_when_it_is_the_bots_own_card() {
    let mut card = message("");
    card.components = vec![panel_components::text("-# Bridge is offline.")];
    let own = card.author.id.get();
    for (application, text) in [(own, Some("-# Bridge is offline.")), (own + 1, None)] {
        let newest = post::newest_message(&card, Id::new(application));
        assert_eq!(newest.message.get(), 500);
        assert_eq!(newest.text.as_deref(), text, "{application}");
    }
}
