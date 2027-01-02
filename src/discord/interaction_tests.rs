use std::num::NonZeroU64;

use serde_json::{Value, json};
use twilight_cache_inmemory::DefaultInMemoryCache;
use twilight_model::application::interaction::Interaction as DiscordInteraction;
use twilight_model::gateway::payload::incoming::{GuildCreate, Ready};
use twilight_model::id::Id;

use super::slash_commands::commands;
use super::{avatar, panel, press, slash_command};
use crate::bridge::{DiscordUser, Event, Interaction, MessageRef, Press, PressKind, SlashCommand};

const SERVER: u64 = 800;
const CHANNEL: u64 = 42;
const ROLE: u64 = 21;
// Discord's MANAGE_GUILD permission bit.
const MANAGE_GUILD: &str = "32";

fn id(value: u64) -> NonZeroU64 {
    NonZeroU64::new(value).unwrap()
}

fn user(id: u64, avatar: Option<&str>) -> Value {
    json!({
        "id": id.to_string(),
        "username": "alice",
        "global_name": "Alice A.",
        "discriminator": "0",
        "avatar": avatar,
    })
}

// An interaction in the shape that the gateway sends, from a member with a nickname in the
// server, or from a user in a DM without `member`.
fn interaction(kind: u8, data: Value, member: Option<(&str, &str)>) -> DiscordInteraction {
    let mut value = json!({
        "id": "500",
        "application_id": "1",
        "type": kind,
        "token": "token-1",
        "version": 1,
        "data": data,
        "channel": { "id": CHANNEL.to_string(), "type": 0 },
        "app_permissions": "0",
        "attachment_size_limit": 10485760,
        "locale": "en-US",
        "entitlements": [],
        "authorizing_integration_owners": {},
    });
    match member {
        Some((nick, permissions)) => {
            value["guild_id"] = json!(SERVER.to_string());
            value["member"] = json!({
                "user": user(7, Some("a_1269e74af4df7417b13759eae50c83dc")),
                "nick": nick,
                "roles": [ROLE.to_string()],
                "joined_at": "2024-01-01T00:00:00.000000+00:00",
                "deaf": false,
                "mute": false,
                "flags": 0,
                "permissions": permissions,
            });
        }
        None => value["user"] = user(7 | (3 << 22), None),
    }
    serde_json::from_value(value).expect("a gateway interaction")
}

fn slash(options: Value, member: Option<(&str, &str)>) -> DiscordInteraction {
    let data = json!({ "id": "2", "name": "ban", "type": 1, "options": options });
    interaction(2, data, member)
}

fn option(name: &str, value: &str) -> Value {
    json!({ "name": name, "type": 3, "value": value })
}

fn discord_interaction() -> Interaction {
    Interaction {
        id: id(500),
        token: "token-1".into(),
    }
}

#[test]
fn a_slash_command_takes_its_options_in_the_order_of_the_definition() {
    let options = json!([
        option("duration", "2 weeks"),
        option("reason", "griefing"),
        option("player", "Steve"),
    ]);
    let command = slash(options, Some(("Ali", MANAGE_GUILD)));
    assert_eq!(
        slash_command(&command),
        Some(SlashCommand {
            interaction: discord_interaction(),
            name: "ban".into(),
            arguments: vec!["Steve".into(), "griefing".into(), "2 weeks".into()],
            channel: id(CHANNEL),
            user: id(7),
            author: DiscordUser {
                display_name: "Ali".into(),
                username: "alice".into(),
                bot: false,
            },
            roles: vec![id(ROLE)],
            manager: true,
            server: Some(id(SERVER)),
        })
    );
}

#[test]
fn a_slash_command_in_a_dm_has_no_server_roles_or_manager() {
    let options = json!([option("player", "Steve"), option("reason", "griefing")]);
    let command = slash_command(&slash(options, None)).expect("a slash command");
    assert_eq!(command.arguments, ["Steve", "griefing", ""]);
    assert_eq!(command.author.display_name, "Alice A.");
    assert_eq!(command.user, id(7 | (3 << 22)));
    assert_eq!(
        (command.roles, command.manager, command.server),
        (Vec::new(), false, None)
    );
}

#[test]
fn a_button_press_names_its_control_and_the_member() {
    let data = json!({ "custom_id": "confirm:600", "component_type": 2 });
    let pressed = interaction(3, data, Some(("Ali", "0")));
    assert_eq!(
        press(&pressed),
        Some(Press {
            interaction: discord_interaction(),
            kind: PressKind::Control,
            control: "confirm:600".into(),
            message: None,
            values: Vec::new(),
            bots: Vec::new(),
            user: id(7),
            username: "alice".into(),
            name: "Ali".into(),
            roles: vec![id(ROLE)],
            manager: false,
            server: Some(id(SERVER)),
        })
    );
}

#[test]
fn a_button_press_names_the_message_that_the_button_is_on() {
    let data = json!({ "custom_id": "confirm:600", "component_type": 2 });
    let mut pressed = interaction(3, data, Some(("Ali", "0")));
    let message = json!({
        "id": "1001",
        "channel_id": "43",
        "author": user(1, None),
        "content": "",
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
    pressed.message = Some(serde_json::from_value(message).expect("a gateway message"));
    assert_eq!(
        press(&pressed).and_then(|press| press.message),
        Some(MessageRef {
            channel: id(43),
            message: id(1001),
        })
    );
}

#[test]
fn a_pick_in_a_dm_has_its_values() {
    let data = json!({
        "custom_id": "cfg:900:set:discord.guild_channel",
        "component_type": 8,
        "values": ["777"],
    });
    let picked = press(&interaction(3, data, None)).expect("a press");
    assert_eq!(picked.values, ["777"]);
    assert_eq!(picked.name, "Alice A.");
    assert_eq!((picked.server, picked.manager), (None, false));
}

// A user without an avatar gets Discord's own picture from the ID: (ID >> 22) % 6.
#[test]
fn a_users_avatar_is_their_own_or_discords_default() {
    let own =
        "https://cdn.discordapp.com/avatars/7/a_1269e74af4df7417b13759eae50c83dc.png?size=128";
    let cases = [
        (user(7, Some("a_1269e74af4df7417b13759eae50c83dc")), own),
        (
            user(7 | (3 << 22), None),
            "https://cdn.discordapp.com/embed/avatars/3.png",
        ),
    ];
    for (user, url) in cases {
        let user = serde_json::from_value(user).expect("a user");
        assert_eq!(avatar(&user), url);
    }
}

#[test]
fn a_member_menu_pick_says_which_picked_users_are_bots() {
    let user = |id: &str, bot: bool| json!({ "id": id, "username": "someone", "discriminator": "0", "avatar": null, "bot": bot });
    let data = json!({
        "custom_id": "cfg:900:link_members:member",
        "component_type": 5,
        "values": ["120", "121"],
        "resolved": { "users": { "120": user("120", true), "121": user("121", false) } },
    });
    let picked = press(&interaction(3, data, Some(("Ali", "0")))).expect("a press");
    assert_eq!(picked.values, ["120", "121"]);
    assert_eq!(picked.bots, [id(120)]);
}

#[test]
fn a_sent_form_gives_the_typed_texts_in_order() {
    let field = |index: u8, value: &str| {
        json!({
            "type": 18,
            "id": index + 1,
            "component": { "type": 4, "id": index + 10, "custom_id": format!("field{index}"), "value": value },
        })
    };
    let data = json!({
        "custom_id": "check:600",
        "components": [field(0, "Bridgy"), field(1, "")],
    });
    let sent = press(&interaction(5, data, Some(("Ali", "0")))).expect("a press");
    assert_eq!(sent.kind, PressKind::Form);
    assert_eq!(sent.control, "check:600");
    assert_eq!(sent.values, ["Bridgy", ""]);
}

#[test]
fn a_slash_command_is_no_press() {
    let command = slash(json!([]), Some(("Ali", "0")));
    assert_eq!(press(&command), None);
}

// The bot's user ID.
const BOT: u64 = 1;

fn server_created(server: u64) -> GuildCreate {
    let value = json!({
        "id": server.to_string(),
        "name": "Lunar Foxes",
        "owner_id": "7",
        "afk_channel_id": null,
        "afk_timeout": 300,
        "application_id": null,
        "banner": null,
        "channels": [{ "id": CHANNEL.to_string(), "type": 0, "name": "bridge", "permission_overwrites": [] }],
        "default_message_notifications": 0,
        "description": null,
        "discovery_splash": null,
        "emojis": [],
        "explicit_content_filter": 0,
        "features": [],
        "icon": null,
        "joined_at": "2024-01-01T00:00:00.000000+00:00",
        "large": false,
        "member_count": 1,
        "members": [{
            "user": user(BOT, None),
            "roles": [],
            "joined_at": "2024-01-01T00:00:00.000000+00:00",
            "deaf": false,
            "mute": false,
            "flags": 0,
        }],
        "mfa_level": 0,
        "nsfw_level": 0,
        "preferred_locale": "en-US",
        "premium_progress_bar_enabled": false,
        "premium_tier": 0,
        "presences": [],
        "roles": [{
            "id": server.to_string(),
            "name": "@everyone",
            "color": 0,
            "colors": { "primary_color": 0, "secondary_color": null, "tertiary_color": null },
            "hoist": false,
            "managed": false,
            "mentionable": false,
            "permissions": "3072",
            "position": 0,
            "flags": 0,
        }],
        "rules_channel_id": null,
        "splash": null,
        "stage_instances": [],
        "stickers": [],
        "system_channel_flags": 0,
        "system_channel_id": null,
        "threads": [],
        "unavailable": false,
        "vanity_url_code": null,
        "verification_level": 0,
        "voice_states": [],
    });
    GuildCreate::Available(serde_json::from_value(value).expect("a gateway server"))
}

// A new gateway connection of a bot that is in these servers.
fn ready(servers: &[u64]) -> Ready {
    let servers: Vec<_> = (servers.iter())
        .map(|server| json!({ "id": server.to_string(), "unavailable": true }))
        .collect();
    serde_json::from_value(json!({
        "application": { "id": "1", "flags": 0 },
        "guilds": servers,
        "resume_gateway_url": "wss://gateway.discord.gg",
        "session_id": "session-1",
        "user": {
            "id": BOT.to_string(),
            "username": "hybridge",
            "discriminator": "0",
            "avatar": null,
            "bot": true,
            "mfa_enabled": false,
        },
        "v": 10,
    }))
    .expect("a gateway ready")
}

fn connected(cache: &DefaultInMemoryCache, servers: &[u64]) {
    let ready = ready(servers);
    cache.update(&ready);
    panel::forget_missing_servers(cache, &ready);
}

// The channels in the access that a press on SERVER sends ahead.
fn channels_at_a_press(cache: &DefaultInMemoryCache) -> Option<Vec<NonZeroU64>> {
    let data = json!({ "custom_id": "confirm:600", "component_type": 2 });
    let pressed = interaction(3, data, Some(("Ali", "0")));
    match panel::access_event(&pressed, cache, Some(Id::new(BOT)))? {
        Event::BotAccess { server, access } => {
            assert_eq!(server, id(SERVER));
            Some(access.channels.into_keys().collect())
        }
        other => panic!("no access: {other:?}"),
    }
}

#[test]
fn a_press_sends_the_access_only_of_a_server_that_the_cache_holds_in_full() {
    let cache = DefaultInMemoryCache::builder()
        .resource_types(panel::CACHED)
        .build();
    let known = Some(vec![id(CHANNEL)]);
    connected(&cache, &[SERVER]);
    assert_eq!(channels_at_a_press(&cache), None, "before its channels");
    cache.update(&server_created(SERVER));
    assert_eq!(channels_at_a_press(&cache), known);
    connected(&cache, &[SERVER]);
    assert_eq!(channels_at_a_press(&cache), None, "unavailable");
    cache.update(&server_created(SERVER));
    assert_eq!(channels_at_a_press(&cache), known, "available again");
    connected(&cache, &[900]);
    assert_eq!(channels_at_a_press(&cache), None, "not listed");
    cache.update(&server_created(SERVER));
    assert_eq!(channels_at_a_press(&cache), known, "joined after Ready");
}

#[test]
fn discord_gets_the_raw_command_only_while_raw_commands_are_on() {
    let raw = |on: bool| {
        commands(on)
            .into_iter()
            .find(|command| command.name == "raw")
    };
    assert_eq!(raw(false), None);
    let command = raw(true).expect("the raw command");
    let options: Vec<_> = (command.options.iter())
        .map(|option| (option.name.as_str(), option.required, option.max_length))
        .collect();
    assert_eq!(options, [("line", Some(true), Some(255))]);
}

// Staff can type a UUID with dashes, or a mention in an option without suggestions, because Discord
// offers no member to mention in the others.
#[test]
fn a_player_option_fits_what_its_command_takes() {
    let commands = commands(false);
    for (name, max_length, suggests) in [
        ("invite", 36, false),
        ("accept", 36, false),
        ("unban", 36, false),
        ("back", 24, false),
        ("unlink", 24, false),
        ("mute", 36, true),
        ("unmute", 36, true),
        ("kick", 36, true),
        ("ban", 36, true),
        ("promote", 36, true),
        ("demote", 36, true),
        ("setrank", 36, true),
        ("member", 16, true),
        ("link", 16, false),
    ] {
        let command = commands.iter().find(|c| c.name == name).unwrap();
        let player = &command.options[0];
        assert_eq!(
            (player.name.as_str(), player.max_length),
            ("player", Some(max_length)),
            "{name}"
        );
        assert_eq!(player.autocomplete.unwrap_or(false), suggests, "{name}");
    }
}

#[test]
fn dice_offers_its_kinds_as_a_menu() {
    let commands = commands(false);
    let dice = commands.iter().find(|c| c.name == "dice").unwrap();
    let option = serde_json::to_value(&dice.options[0]).unwrap();
    let choices = json!([
        {"name": "normal", "value": "normal"},
        {"name": "high", "value": "high"},
    ]);
    assert_eq!(
        (&option["name"], &option["choices"]),
        (&json!("kind"), &choices)
    );
}
