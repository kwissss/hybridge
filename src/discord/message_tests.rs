use std::collections::HashMap;

use serde_json::{Value, json};
use twilight_cache_inmemory::DefaultInMemoryCache;
use twilight_model::channel::{Channel, Message};
use twilight_model::gateway::payload::incoming::ChannelCreate;

use super::{discord_message, panel};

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
