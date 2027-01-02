use std::collections::HashMap;
use std::num::NonZeroU64;
use std::time::Duration;

use serde_json::{Value, json};
use twilight_cache_inmemory::DefaultInMemoryCache;
use twilight_model::channel::{Channel, Message};
use twilight_model::gateway::payload::incoming::{ChannelCreate, MessageCreate, RoleCreate};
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
    let received = discord_message(message("see <#43> please"), &cache, None, None, false);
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
    let received = discord_message(message("<#43> <#90>"), &cache, None, None, false);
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
        false,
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
    let received = discord_message(forward(&snapshots), &cache, None, None, false);
    assert!(received.forwarded);
    assert_eq!(received.content, "first");
}

#[test]
fn a_message_holds_the_names_of_its_stickers() {
    let cache = empty_cache();
    let mut value = serde_json::to_value(message("look")).expect("a message as JSON");
    value["sticker_items"] = json!([{ "id": "200", "name": "Wave", "format_type": 1 }]);
    let sticker = serde_json::from_value(value).expect("a gateway message");
    let received = discord_message(sticker, &cache, None, None, false);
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
        discord_message(message, &cache, None, test_webhook, false)
            .author
            .bot
    };
    assert!(!from_webhook(Some(70), Some(70)), "the test webhook");
    assert!(from_webhook(Some(71), Some(70)), "another webhook");
    assert!(from_webhook(Some(70), None), "no test webhook is set");
    assert!(!from_webhook(None, Some(70)), "a member");
}

#[test]
fn a_reply_names_the_member_who_wrote_its_target() {
    let mut target = serde_json::to_value(message("")).expect("a message as JSON");
    target["author"]["id"] = json!("8");
    let mut value = serde_json::to_value(message("hi")).expect("a message as JSON");
    value["referenced_message"] = target;
    let reply = serde_json::from_value(value).expect("a gateway message");
    let received = discord_message(reply, &empty_cache(), None, None, false);
    let reply_to = received.reply_to.expect("a reply");
    assert_eq!(reply_to.user.get(), 8);
}

// The channel can still hold relayed lines that name the player in an embed.
#[test]
fn a_reply_to_a_post_of_the_bridge_that_is_no_card_holds_no_text_of_it() {
    let mut target = serde_json::to_value(message("")).expect("a message as JSON");
    target["embeds"] = json!([{ "type": "rich", "author": { "name": "Steve" } }]);
    let mut value = serde_json::to_value(message("hi")).expect("a message as JSON");
    value["referenced_message"] = target;
    let reply = serde_json::from_value(value).expect("a gateway message");
    let received = discord_message(reply, &empty_cache(), Some(Id::new(7)), None, false);
    let reply_to = received.reply_to.expect("a reply");
    assert_eq!(reply_to.bridge_post.as_deref(), Some(""));
}

const AUDIO_URL: &str = "https://cdn.discordapp.com/attachments/1/2/voice-message.ogg";

// The fields of a message with one audio file, with `duration_secs` left out when it is null.
fn audio(flags: u64, duration_secs: Value) -> Value {
    let mut file = json!({
        "id": "300",
        "filename": "voice-message.ogg",
        "size": 1000,
        "url": AUDIO_URL,
        "proxy_url": "https://media.discordapp.net/attachments/1/2/voice-message.ogg",
        "content_type": "audio/ogg",
    });
    if !duration_secs.is_null() {
        file["duration_secs"] = duration_secs;
    }
    json!({ "flags": flags, "attachments": [file] })
}

fn message_with(fields: &Value) -> Message {
    let mut value = serde_json::to_value(message("")).expect("a message as JSON");
    for (field, content) in fields.as_object().expect("the fields of a message") {
        value[field] = content.clone();
    }
    serde_json::from_value(value).expect("a gateway message")
}

// Discord's flag IS_VOICE_MESSAGE.
const VOICE: u64 = 8192;

#[test]
fn a_voice_message_holds_its_length_and_no_attachment() {
    let length = |millis| Some(Duration::from_millis(millis));
    let cases = [
        ("a voice message", json!(11.5), length(11_500)),
        ("without a length", Value::Null, None),
        ("with a negative length", json!(-3.0), None),
        ("with a length past every duration", json!(1e300), None),
    ];
    for (name, duration_secs, length) in cases {
        let fields = audio(VOICE, duration_secs);
        for (forwarded, message) in [
            (false, message_with(&fields)),
            (true, forward(std::slice::from_ref(&fields))),
        ] {
            let received = discord_message(message, &empty_cache(), None, None, false);
            assert_eq!(received.forwarded, forwarded, "{name}");
            assert_eq!(
                received.voice_message,
                Some(crate::bridge::VoiceMessage { length }),
                "{name}, forwarded {forwarded}"
            );
            assert_eq!(received.attachments, [], "{name}, forwarded {forwarded}");
        }
    }
}

#[test]
fn an_audio_file_with_a_length_stays_an_attachment() {
    let fields = audio(0, json!(11.5));
    for message in [
        message_with(&fields),
        forward(std::slice::from_ref(&fields)),
    ] {
        let received = discord_message(message, &empty_cache(), None, None, false);
        assert_eq!(received.voice_message, None);
        assert_eq!(
            received.attachments,
            [Attachment {
                url: AUDIO_URL.into(),
                content_type: Some("audio/ogg".into()),
            }]
        );
    }
}

#[test]
fn a_message_holds_the_question_of_its_poll() {
    let poll = |question: Value| {
        json!({ "poll": {
            "question": question,
            "answers": [{ "answer_id": 1, "poll_media": { "text": "Monday" } }],
            "expiry": "2026-12-22T00:00:00.000000+00:00",
            "allow_multiselect": false,
            "layout_type": 1,
        } })
    };
    let cases = [
        (
            "a poll",
            poll(json!({ "text": "Which day?" })),
            Some("Which day?"),
        ),
        ("a poll without a question", poll(json!({})), Some("")),
        ("no poll", json!({}), None),
    ];
    for (name, fields, question) in cases {
        let received = discord_message(message_with(&fields), &empty_cache(), None, None, false);
        assert_eq!(received.poll.as_deref(), question, "{name}");
    }
}

#[test]
fn a_mention_names_a_member_as_the_server_shows_them() {
    let person = |id: u64, name: &str, display_name: Option<&str>| {
        json!({
            "id": id.to_string(),
            "username": name,
            "global_name": display_name,
            "discriminator": "0",
            "avatar": null,
            "public_flags": 0,
        })
    };
    let member = |nick: Option<&str>| {
        json!({
            "nick": nick,
            "roles": [],
            "joined_at": "2026-12-01T00:00:00.000000+00:00",
            "deaf": false,
            "mute": false,
            "flags": 0,
        })
    };
    let cache = empty_cache();
    let people = [
        (
            "a nickname",
            11,
            "amy_1",
            Some("Amy"),
            Some("Captain Amy"),
            "Captain Amy",
        ),
        (
            "only a display name",
            12,
            "bob_1998",
            Some("Bob The Builder"),
            None,
            "Bob The Builder",
        ),
        ("neither", 13, "carl", None, None, "carl"),
    ];
    // Each of them wrote a message before.
    for (_, id, name, display_name, nick, _) in people {
        let author = person(id, name, display_name);
        let wrote = message_with(&json!({ "author": author, "member": member(nick) }));
        cache.update(&MessageCreate {
            channel_type: None,
            message: wrote,
        });
    }
    let unknown = [
        ("no message yet", 14, "dora_7", Some("Dora"), None, "dora_7"),
        (
            "no message yet, with a nickname",
            15,
            "eve_7",
            None,
            Some("Eve"),
            "Eve",
        ),
    ];
    for (case, id, name, display_name, nick, shown) in people.into_iter().chain(unknown) {
        let mut mention = person(id, name, display_name);
        mention["member"] = member(nick);
        let message = message_with(&json!({ "mentions": [mention] }));
        let received = discord_message(message, &cache, None, None, false);
        let expected = HashMap::from([(id, shown.to_string())]);
        assert_eq!(received.names.users, expected, "{case}");
    }
    // Carl changed the username after the message.
    let mut mention = person(13, "carla", None);
    mention["member"] = member(None);
    let message = message_with(&json!({ "mentions": [mention] }));
    let received = discord_message(message, &cache, None, None, false);
    let expected = HashMap::from([(13, "carla".to_string())]);
    assert_eq!(received.names.users, expected);
}

// The core drops a resent message that is too old.
#[test]
fn a_message_that_comes_during_a_resume_is_marked_as_resent() {
    for resuming in [true, false] {
        let received = discord_message(message("hi"), &empty_cache(), None, None, resuming);
        assert_eq!(received.resent, resuming);
    }
}
