use super::player_links::link;
use super::*;

// The Discord author of `message`, linked to Steve.
fn linked_settings() -> Kept {
    Kept {
        links: vec![link(9, "Steve")],
        player_names: super::player_links::directory_knows(&["Steve"]),
        ..Kept::default()
    }
}

pub(crate) fn mute(uuid: PlayerUuid, seconds: u64, accounts: &[u64]) -> Mute {
    Mute {
        uuid,
        left: Duration::from_secs(seconds),
        accounts: (accounts.iter())
            .map(|account| NonZeroU64::new(*account).unwrap())
            .collect(),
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
        actions.contains(&Action::Reply { channel: GUILD_CHANNEL, message: MESSAGE_ID, card: Card { footnote: None,
spaced: false,
undivided_buttons: false,
                color: Some(RED),
                head: None,
                waits: None,
                sections: vec!["Alice, Steve is muted in guild chat for 1h 0m more, so this message didn't reach the game.".into()],
                buttons: Vec::new(),
            } }),
        "{actions:?}"
    );
    let later = now + Duration::from_secs(3600);
    assert_eq!(
        without_saves(core.handle(discord("Alice", "back"), later)),
        [gc("Alice: back")]
    );
}

#[test]
fn an_unmute_ends_the_block_at_once() {
    let (mut core, now) = connected_core_with(linked_settings());
    core.handle(line("[MVP++] Boss has muted [VIP] Steve for 2h 30m"), now);
    let actions = core.handle(discord("Alice", "hi"), now);
    assert!(
        actions.iter().any(|action| matches!(action, Action::Reply { card, .. } if card.sections[0].contains("for 2h 30m more"))),
        "{actions:?}"
    );
    assert_eq!(
        core.handle(line("[MVP++] Boss has unmuted [VIP] Steve"), now)[0],
        Action::Save(Part::Mutes(Vec::new()))
    );
    assert_eq!(core.handle(discord("Alice", "hi"), now), [gc("Alice: hi")]);
}

#[test]
fn only_a_linked_player_mute_blocks() {
    let cases = [
        (
            "unlinked author",
            Kept::default(),
            "[MVP++] Boss has muted [VIP] Steve for 1h",
        ),
        // Hypixel names the officer who muted the guild chat, and the officer is not muted.
        (
            "guild chat mute",
            Kept {
                links: vec![link(9, "Boss")],
                player_names: super::player_links::directory_knows(&["Boss"]),
                ..Kept::default()
            },
            "[MVP++] Boss has muted the guild chat for 1h",
        ),
        (
            "another player",
            linked_settings(),
            "[MVP++] Boss has muted [VIP] Alex for 1h",
        ),
    ];
    for (label, kept, mute) in cases {
        let (mut core, now) = connected_core_with(kept);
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
    let (mut core, now) = connected_core_with(Kept {
        mutes: vec![mute(STEVE, 600, &[])],
        ..linked_settings()
    });
    assert!(blocked(&core.handle(discord("Alice", "hi"), now)));
    // The time left counts from the first event, two seconds before `now`.
    let later = now + Duration::from_secs(598);
    assert_eq!(
        without_saves(core.handle(discord("Alice", "back"), later)),
        [gc("Alice: back")]
    );
}

#[test]
fn a_mute_is_stored_by_uuid() {
    let (mut core, now) = connected_core_with(Kept {
        player_names: vec![PlayerName {
            uuid: STEVE,
            name: "Steve".into(),
            at: wall(0),
        }],
        ..linked_settings()
    });
    let actions = core.handle(line("[MVP++] Boss has muted [VIP] Steve for 1h"), now);
    let saved = Action::Save(Part::Mutes(vec![mute(STEVE, 3600, &[9])]));
    assert_eq!(actions[0], saved, "{actions:?}");
    assert!(blocked(&core.handle(discord("Alice", "hi"), now)));
}

// A mute goes by UUID, so a player whom the directory does not know waits for Mojang.
#[test]
fn a_mute_of_a_player_whom_the_directory_does_not_know_waits_for_it() {
    let (mut core, now) = connected_core_with(Kept {
        links: vec![link(9, "Steve")],
        ..Kept::default()
    });
    let actions = core.handle(line("[MVP++] Boss has muted [VIP] Steve for 1h"), now);
    assert!(
        actions.contains(&Action::Fetch(Fetch::UuidOfName("steve".into()))),
        "{actions:?}"
    );
    let actions = core.handle(super::player_links::mojang("Steve"), now);
    assert!(
        actions.contains(&Action::Save(Part::Mutes(vec![mute(STEVE, 3600, &[9])]))),
        "{actions:?}"
    );
    assert!(blocked(&core.handle(discord("Alice", "hi"), now)));
}

#[test]
fn a_mute_of_a_player_whom_mojang_cannot_name_blocks_nothing() {
    let (mut core, now) = connected_core_with(Kept {
        links: vec![link(9, "Steve")],
        ..Kept::default()
    });
    core.handle(line("[MVP++] Boss has muted [VIP] Steve for 1h"), now);
    let actions = core.handle(no_player("steve"), now);
    assert!(
        !actions
            .iter()
            .any(|action| matches!(action, Action::Save(Part::Mutes(_)))),
        "{actions:?}"
    );
    assert!(!blocked(&core.handle(discord("Alice", "hi"), now)));
}

// Players can write anything after "for", so a length that Hypixel never writes changes nothing.
#[test]
fn a_mute_with_a_length_that_hypixel_never_writes_blocks_nothing() {
    let cases = [
        ("multi-byte last character", "1h𖭛"),
        ("product past u64", "9999999999999999999h"),
        (
            "sum past u64",
            "10000000000000000000s 10000000000000000000s",
        ),
        ("end past any clock", "200000000000000d"),
    ];
    for (label, length) in cases {
        let (mut core, now) = connected_core_with(linked_settings());
        let mute = format!("[MVP++] Boss has muted [VIP] Steve for {length}");
        let actions = core.handle(line(&mute), now);
        assert!(
            !actions
                .iter()
                .any(|action| matches!(action, Action::Save(Part::Mutes(_)))),
            "{label}: {actions:?}"
        );
        assert!(
            !blocked(&core.handle(discord("Alice", "hi"), now)),
            "{label}"
        );
    }
    let (mut core, now) = connected_core_with(linked_settings());
    core.handle(line("[MVP++] Boss has muted [VIP] Steve for 1d 1h"), now);
    assert!(blocked(&core.handle(discord("Alice", "hi"), now)));
}

#[test]
fn the_mute_reply_escapes_the_members_display_name() {
    let (mut core, now) = connected_core_with(linked_settings());
    core.handle(line("[MVP++] Boss has muted [VIP] Steve for 1h"), now);
    let actions = core.handle(discord("*Al_ice* <@&5>", "hi"), now);
    let text = "\\*Al\\_ice\\* \\<\\@&5>, Steve is muted in guild chat for 1h 0m more, so this message didn't reach the game.";
    assert!(
        actions
            .iter()
            .any(|action| matches!(action, Action::Reply { card, .. } if card.sections == [text])),
        "{actions:?}"
    );
}

#[test]
fn a_muted_member_gets_one_reply_for_messages_within_ten_minutes() {
    let (mut core, now) = connected_core_with(linked_settings());
    core.handle(line("[MVP++] Boss has muted [VIP] Steve for 1h"), now);
    let mut actions = core.handle(discord_with_id(1001, "hi"), now);
    let soon = now + Duration::from_secs(599);
    actions.extend(core.handle(discord_with_id(1002, "hello?"), soon));
    let replies = |actions: &[Action]| {
        (actions.iter())
            .filter(|action| matches!(action, Action::Reply { .. }))
            .count()
    };
    assert_eq!(replies(&actions), 1, "{actions:?}");
    for id in [1001, 1002] {
        let reaction = rejected(NonZeroU64::new(id).unwrap());
        assert!(actions.contains(&reaction), "{id}: {actions:?}");
    }
    let later = now + Duration::from_secs(600);
    let actions = core.handle(discord_with_id(1003, "still?"), later);
    assert_eq!(replies(&actions), 1, "{actions:?}");
}
