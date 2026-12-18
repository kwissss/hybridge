use super::auto_links::{STEVE, link};
use super::*;

// The Discord author of `message`, linked to Steve.
fn linked_settings() -> Settings {
    Settings {
        links: vec![link(9, "Steve")],
        ..settings()
    }
}

fn blocked(actions: &[Action]) -> bool {
    actions.contains(&rejected(MESSAGE_ID))
        && !actions
            .iter()
            .any(|action| matches!(action, Action::SendInGame(_)))
}

#[test]
fn a_game_mute_keeps_the_linked_members_messages_out_of_the_game() {
    let (mut core, now) = connected_core_with(linked_settings());
    core.handle(line("[MVP++] Boss has muted [VIP] Steve for 1h"), now);
    let actions = core.handle(discord("Alice", "hi"), now);
    assert!(blocked(&actions), "{actions:?}");
    assert!(
        actions.contains(&Action::Reply {
            channel: GUILD_CHANNEL,
            message: MESSAGE_ID,
            embed: Embed {
                author: None,
                icon_url: None,
                color: RED,
                description: "Alice, Steve is muted in guild chat for 1h 0m more, so this message did not reach the game.".into(),
                fields: Vec::new(),
            },
            buttons: Vec::new(),
        }),
        "{actions:?}"
    );
    let later = now + Duration::from_secs(3600);
    assert_eq!(
        core.handle(discord("Alice", "back"), later),
        [gc("Alice: back")]
    );
}

#[test]
fn an_unmute_ends_the_block_at_once() {
    let (mut core, now) = connected_core_with(linked_settings());
    core.handle(line("[MVP++] Boss has muted [VIP] Steve for 2h 30m"), now);
    let actions = core.handle(discord("Alice", "hi"), now);
    assert!(
        actions.iter().any(|action| matches!(action, Action::Reply { embed, .. } if embed.description.contains("for 2h 30m more"))),
        "{actions:?}"
    );
    assert_eq!(
        core.handle(line("[MVP++] Boss has unmuted [VIP] Steve"), now)[0],
        Action::SaveMutes(Vec::new())
    );
    assert_eq!(core.handle(discord("Alice", "hi"), now), [gc("Alice: hi")]);
}

#[test]
fn only_a_linked_player_mute_blocks() {
    let cases = [
        (
            "unlinked author",
            settings(),
            "[MVP++] Boss has muted [VIP] Steve for 1h",
        ),
        // Hypixel names the officer who muted the guild chat, and the officer is not muted.
        (
            "guild chat mute",
            Settings {
                links: vec![link(9, "Boss")],
                ..settings()
            },
            "[MVP++] Boss has muted the guild chat for 1h",
        ),
        (
            "another player",
            linked_settings(),
            "[MVP++] Boss has muted [VIP] Alex for 1h",
        ),
    ];
    for (label, settings, mute) in cases {
        let (mut core, now) = connected_core_with(settings);
        core.handle(line(mute), now);
        assert_eq!(
            core.handle(discord("Alice", "hi"), now),
            [gc("Alice: hi")],
            "{label}"
        );
    }
    let (mut core, now) = connected_core_with(linked_settings());
    core.handle(line("[MVP++] Boss has muted [VIP] Steve for 1h"), now);
    assert!(blocked(&core.handle(discord("Alice", "hi"), now)));
}

#[test]
fn mutes_from_the_store_hold_after_a_restart() {
    let (mut core, now) = connected_core_with(Settings {
        mutes: vec![("Steve".into(), Duration::from_secs(600))],
        ..linked_settings()
    });
    assert!(blocked(&core.handle(discord("Alice", "hi"), now)));
    // The time left counts from the first event, two seconds before `now`.
    let later = now + Duration::from_secs(598);
    assert_eq!(
        core.handle(discord("Alice", "back"), later),
        [gc("Alice: back")]
    );
}

#[test]
fn a_mute_is_stored_by_uuid() {
    let (mut core, now) = connected_core_with(Settings {
        player_names: vec![PlayerName {
            uuid: STEVE.into(),
            name: "Steve".into(),
            at: wall(0),
        }],
        ..linked_settings()
    });
    let actions = core.handle(line("[MVP++] Boss has muted [VIP] Steve for 1h"), now);
    let saved = Action::SaveMutes(vec![(STEVE.into(), Duration::from_secs(3600))]);
    assert_eq!(actions[0], saved, "{actions:?}");
    assert!(blocked(&core.handle(discord("Alice", "hi"), now)));
}
