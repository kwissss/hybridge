use super::link_members::server_member;
use super::*;

// Recorded from the Mojang and Hypixel APIs on 2026-11-29. The player names kwis. as its
// Discord account.
pub(super) const MOJANG_POLARBLUNK: &str = include_str!("fixtures/mojang_polarblunk.json");
pub(super) const HYPIXEL_PLAYER: &str = include_str!("fixtures/hypixel_player_polarblunk.json");

pub(super) const MOJANG_STEVE: &str = r#"{"id":"8667ba71b85a4004af54457a9734eed7","name":"Steve"}"#;

pub(super) fn id(id: u64) -> NonZeroU64 {
    NonZeroU64::new(id).unwrap()
}

// The UUID of a test player, and a made-up one for any other player.
pub(super) fn uuid_for(player: &str) -> PlayerUuid {
    match player {
        "Steve" => STEVE,
        "PolarBlunk" => POLARBLUNK,
        "Alex" => ALEX,
        "Bob" => BOB,
        "Carl" => CARL,
        "Dave" => DAVE,
        _ => {
            // A name longer than 16 characters keeps its last 16, which fit a UUID.
            let hex: String = player.bytes().map(|byte| format!("{byte:02x}")).collect();
            let hex = &hex[hex.len().saturating_sub(32)..];
            player_uuid(&format!("{hex:0>32}"))
        }
    }
}

// The player directory stores Mojang's answer for Steve, 2 seconds after the wall clock started.
pub(super) fn steve_stored() -> Action {
    Action::Save(Part::PlayerNames(RowChanges {
        written: vec![PlayerName {
            uuid: STEVE,
            name: "Steve".into(),
            at: wall(2),
        }],
        removed: vec![],
    }))
}

// Mojang's answer for the player, with the UUID of uuid_for.
pub(super) fn mojang(player: &str) -> Event {
    let body = format!(r#"{{"id":"{}","name":"{player}"}}"#, uuid_for(player));
    fetched(Fetch::UuidOfName(player.to_ascii_lowercase()), &body)
}

pub(super) fn link(discord: u64, player: &str) -> Link {
    Link {
        discord: id(discord),
        uuid: uuid_for(player),
    }
}

// The player directory's answers for linked players, so that it knows their UUIDs at start.
pub(super) fn directory_knows(players: &[&str]) -> Vec<PlayerName> {
    players
        .iter()
        .map(|player| PlayerName {
            uuid: uuid_for(player),
            name: player.to_string(),
            at: wall(0),
        })
        .collect()
}

pub(super) fn named(discord: Option<&str>) -> String {
    match discord {
        Some(name) => format!(
            r#"{{"success":true,"player":{{"socialMedia":{{"links":{{"DISCORD":"{name}"}}}}}}}}"#
        ),
        None => r#"{"success":true,"player":{"socialMedia":{"links":{}}}}"#.into(),
    }
}

pub(super) fn found(username: &str, member: Option<u64>) -> Event {
    found_on(None, username, member)
}

pub(super) fn found_on(server: Option<NonZeroU64>, username: &str, member: Option<u64>) -> Event {
    Event::MemberFound {
        server,
        username: username.into(),
        search: member.map_or(MemberSearch::NoMember, |member| {
            MemberSearch::Member(server_member(member, username, None, None))
        }),
    }
}

pub(super) fn press(button: &str, user: u64) -> Event {
    Event::Press(Press {
        interaction: interaction("b1"),
        kind: PressKind::Control,
        control: button.into(),
        message: None,
        values: Vec::new(),
        bots: Vec::new(),
        user: id(user),
        name: "Alice".into(),
        avatar: String::new(),
        roles: Vec::new(),
        manager: false,
        server: Some(SERVER),
    })
}
