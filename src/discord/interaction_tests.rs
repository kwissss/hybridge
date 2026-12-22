use std::num::NonZeroU64;

use serde_json::{Value, json};
use twilight_model::application::interaction::Interaction as DiscordInteraction;

use super::{press, slash_command};
use crate::bridge::{DiscordUser, Interaction, MessageRef, Press, PressKind, SlashCommand};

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
fn a_button_press_names_its_control_and_the_members_avatar() {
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
            name: "Ali".into(),
            avatar: "https://cdn.discordapp.com/avatars/7/a_1269e74af4df7417b13759eae50c83dc.png?size=128".into(),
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

// A user without an avatar gets Discord's own picture from the ID: (ID >> 22) % 6.
#[test]
fn a_pick_in_a_dm_has_its_values_and_the_default_avatar() {
    let data = json!({
        "custom_id": "cfg:900:set:discord.guild_channel",
        "component_type": 8,
        "values": ["777"],
    });
    let picked = press(&interaction(3, data, None)).expect("a press");
    assert_eq!(picked.values, ["777"]);
    assert_eq!(picked.name, "Alice A.");
    assert_eq!(
        picked.avatar,
        "https://cdn.discordapp.com/embed/avatars/3.png"
    );
    assert_eq!((picked.server, picked.manager), (None, false));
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
