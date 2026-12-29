use tracing::info;

use crate::bridge::{NamedPlayer, PlayerLog};

// tracing leaves a field with the value None out of the line.
pub(super) fn write(log: &PlayerLog) {
    match log {
        PlayerLog::JoinedGuild(player) => {
            let (player_uuid, player_name) = parts(player);
            info!(player_uuid, player_name, "a player joined the guild");
        }
        PlayerLog::LeftGuild(player) => {
            let (player_uuid, player_name) = parts(player);
            info!(player_uuid, player_name, "a player left the guild");
        }
        PlayerLog::Kicked(player) => {
            let (player_uuid, player_name) = parts(player);
            info!(
                player_uuid,
                player_name, "a player was kicked from the guild"
            );
        }
        PlayerLog::Linked { discord, player } => {
            let (player_uuid, player_name) = parts(player);
            info!(player_uuid, player_name, discord_user = %discord, "a link was made");
        }
        PlayerLog::Unlinked { discord, player } => {
            let (player_uuid, player_name) = parts(player);
            info!(player_uuid, player_name, discord_user = %discord, "a link was removed");
        }
        PlayerLog::Renamed { uuid, old, new } => {
            let (player_uuid, old_name, new_name) = (uuid.as_str(), &**old, &**new);
            info!(
                player_uuid,
                old_name, new_name, "a guild member has a new name"
            );
        }
    }
}

pub(super) fn parts(player: &NamedPlayer) -> (Option<&str>, Option<&str>) {
    let uuid = player.uuid.as_ref().map(|uuid| uuid.as_str());
    (uuid, player.name.as_deref())
}

#[cfg(test)]
mod tests {
    use std::io::{Read, pipe};
    use std::num::NonZeroU64;
    use std::sync::Arc;

    use serde_json::{Value, json};

    use crate::bridge::tests::STEVE;
    use crate::bridge::{Action, NamedPlayer, PlayerLog};
    use crate::effects::Effects;
    use crate::effects::apply::tests::effects;

    // The level, the text, and the other fields of the one line that this logs.
    async fn logged(effects: &Effects, log: PlayerLog) -> (String, String, Value) {
        let (mut read, stdout) = pipe().expect("a pipe opens");
        let subscriber = tracing_subscriber::fmt()
            .json()
            .with_writer(Arc::new(stdout))
            .finish();
        let guard = tracing::subscriber::set_default(subscriber);
        effects.apply(Action::LogPlayer(log), None).await;
        // Its end closes the pipe, so the read ends.
        drop(guard);
        let mut line = String::new();
        read.read_to_string(&mut line).expect("the line is text");
        let mut line: Value = serde_json::from_str(&line).expect("one line of JSON");
        let text = |value: Value| value.as_str().expect("text").to_string();
        let level = text(line["level"].take());
        let message = text(line["fields"]["message"].take());
        let mut fields = line["fields"].take();
        fields.as_object_mut().expect("fields").remove("message");
        (level, message, fields)
    }

    #[tokio::test]
    async fn the_line_has_the_uuid_and_the_name_as_fields() {
        let (effects, _queues) = effects();
        let uuid = STEVE;
        let discord = NonZeroU64::new(7).unwrap();
        let steve = || NamedPlayer {
            uuid: Some(uuid),
            name: Some("Steve".into()),
        };
        let only_name = NamedPlayer {
            uuid: None,
            ..steve()
        };
        let both = json!({"player_uuid": uuid.as_str(), "player_name": "Steve"});
        let link = json!({
            "player_uuid": uuid.as_str(), "player_name": "Steve", "discord_user": "7",
        });
        let linked = PlayerLog::Linked {
            discord,
            player: steve(),
        };
        let unlinked = PlayerLog::Unlinked {
            discord,
            player: steve(),
        };
        let renamed = PlayerLog::Renamed {
            uuid,
            old: "OldSteve".into(),
            new: "Steve".into(),
        };
        let names = json!({
            "player_uuid": uuid.as_str(), "old_name": "OldSteve", "new_name": "Steve",
        });
        for (log, text, fields) in [
            (
                PlayerLog::JoinedGuild(steve()),
                "a player joined the guild",
                both.clone(),
            ),
            (
                PlayerLog::LeftGuild(steve()),
                "a player left the guild",
                both.clone(),
            ),
            (
                PlayerLog::Kicked(steve()),
                "a player was kicked from the guild",
                both,
            ),
            (
                PlayerLog::LeftGuild(only_name),
                "a player left the guild",
                json!({"player_name": "Steve"}),
            ),
            (linked, "a link was made", link.clone()),
            (unlinked, "a link was removed", link),
            (renamed, "a guild member has a new name", names),
        ] {
            assert_eq!(
                logged(&effects, log).await,
                ("INFO".into(), text.into(), fields)
            );
        }
    }
}
