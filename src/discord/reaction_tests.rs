use std::num::NonZeroU64;

use serde_json::{Value, json};
use twilight_model::gateway::payload::incoming::ReactionAdd;

use super::reaction::reaction;
use crate::bridge::{DiscordUser, ReactedEmoji, Reaction};

// A reaction in the shape that the gateway sends, with these fields changed.
fn added(changes: Value) -> ReactionAdd {
    let mut value = json!({
        "user_id": "7",
        "channel_id": "42",
        "message_id": "900",
        "guild_id": "800",
        "member": {
            "user": {
                "id": "7",
                "username": "loaf",
                "global_name": "Loaf",
                "discriminator": "0",
                "avatar": null,
            },
            "nick": null,
            "roles": [],
            "joined_at": "2026-01-01T00:00:00.000000+00:00",
            "deaf": false,
            "mute": false,
            "flags": 0,
        },
        "emoji": { "id": null, "name": "🔥" },
        "burst": false,
        "type": 0,
    });
    for (field, change) in changes.as_object().expect("the changed fields") {
        match change.as_object().filter(|_| field == "member") {
            Some(member) => {
                for (field, change) in member {
                    value["member"][field] = change.clone();
                }
            }
            None => value[field] = change.clone(),
        }
    }
    serde_json::from_value(value).expect("a gateway reaction")
}

fn id(id: u64) -> NonZeroU64 {
    NonZeroU64::new(id).unwrap()
}

fn from_loaf(name: &str, emoji: ReactedEmoji) -> Reaction {
    Reaction {
        channel: id(42),
        message: id(900),
        user: id(7),
        author: DiscordUser {
            display_name: name.into(),
            username: "loaf".into(),
            bot: false,
        },
        emoji,
    }
}

#[test]
fn a_reaction_names_the_member_the_message_and_the_emoji() {
    let fire = || ReactedEmoji::Unicode("🔥".into());
    let custom = json!({ "id": "77", "name": "PepeLaugh", "animated": true });
    let cases = [
        (json!({}), from_loaf("Loaf", fire())),
        (
            json!({ "member": { "nick": "Loaf of Bread" } }),
            from_loaf("Loaf of Bread", fire()),
        ),
        (
            json!({ "emoji": custom }),
            from_loaf("Loaf", ReactedEmoji::Custom("PepeLaugh".into())),
        ),
    ];
    for (changes, expected) in cases {
        let case = changes.to_string();
        assert_eq!(reaction(added(changes)), Some(expected), "{case}");
    }
    let bot =
        json!({ "id": "7", "username": "loaf", "discriminator": "0", "avatar": null, "bot": true });
    let bot = reaction(added(json!({ "member": { "user": bot } })));
    assert!(bot.is_some_and(|bot| bot.author.bot));
}

#[test]
fn a_reaction_without_a_member_or_an_emoji_name_is_left_out() {
    let fire = from_loaf("Loaf", ReactedEmoji::Unicode("🔥".into()));
    let cases = [
        (json!({}), Some(fire)),
        (json!({ "member": null }), None),
        (json!({ "emoji": { "id": "77", "name": null } }), None),
    ];
    for (changes, expected) in cases {
        let case = changes.to_string();
        assert_eq!(reaction(added(changes)), expected, "{case}");
    }
}
