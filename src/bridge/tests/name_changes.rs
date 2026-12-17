use super::auto_links::{MOJANG_STEVE, STEVE};
use super::*;

const MEMBER: u64 = 7;

// The format of the captured /g members output, with Steve added as a member.
const MEMBERS: [&str; 11] = [
    "-----------------------------------------------------",
    "Guild Name: TEST Guild Pls Ignore",
    "",
    "                             -- Guild Master --",
    "[VIP+] KRISTIAAAAAAAAAN ●  ",
    "",
    "                             -- Member --",
    "[VIP] Steve ●  ",
    "Total Members: 2",
    "Online Members: 1",
    "-----------------------------------------------------",
];

fn member() -> NonZeroU64 {
    NonZeroU64::new(MEMBER).unwrap()
}

// Steve was OldSteve when the bridge last saw him.
fn name_changed_settings(linked: bool) -> Settings {
    Settings {
        links: if linked {
            vec![Link {
                discord: member(),
                minecraft: "OldSteve".into(),
            }]
        } else {
            Vec::new()
        },
        last_seen: vec![Seen {
            uuid: STEVE.into(),
            name: "OldSteve".into(),
            at: std::time::UNIX_EPOCH + Duration::from_secs(1_690_000_000),
        }],
        roles: RoleSync {
            nicknames: true,
            ..RoleSync::default()
        },
        ..settings()
    }
}

fn name_change_notice() -> Action {
    Action::PostEmbeds {
        channel: OFFICER_CHANNEL,
        embeds: vec![notification("OldSteve is now Steve", "Steve", YELLOW)],
        relayed: Vec::new(),
    }
}

fn new_nickname() -> Action {
    Action::SyncRoles {
        channel: Some(GUILD_CHANNEL),
        member: member(),
        add: Vec::new(),
        remove: Vec::new(),
        nickname: Some("Steve".into()),
    }
}

fn saved_link() -> Action {
    Action::SaveLinks(vec![Link {
        discord: member(),
        minecraft: "Steve".into(),
    }])
}

// The member list lacks OldSteve, so Mojang names the UUID of the unknown Steve.
fn list_then_mojang(core: &mut Core, now: Instant) -> Vec<Action> {
    let sent = sends(core.handle(Event::BridgeAccount("KRISTIAAAAAAAAAN".into()), now));
    assert_eq!(sent, [Action::SendInGame("g members".into())]);
    let listed: Vec<Action> = MEMBERS
        .iter()
        .flat_map(|text| core.handle(line(text), now))
        .collect();
    assert!(
        listed.contains(&Action::Fetch(Fetch::Uuid("steve".into()))),
        "{listed:?}"
    );
    core.handle(fetched(Fetch::Uuid("steve".into()), MOJANG_STEVE), now)
}

fn officer_posts(actions: &[Action]) -> Vec<&Action> {
    actions
        .iter()
        .filter(|action| {
            matches!(action, Action::PostEmbeds { channel, .. } if *channel == OFFICER_CHANNEL)
        })
        .collect()
}

#[test]
fn a_linked_members_name_change_tells_the_officers_and_moves_the_link() {
    let (mut core, now) = connected_core_with(name_changed_settings(true));
    let actions = list_then_mojang(&mut core, now);
    assert_eq!(
        officer_posts(&actions),
        [&name_change_notice()],
        "{actions:?}"
    );
    assert!(actions.contains(&saved_link()), "{actions:?}");
    assert!(actions.contains(&new_nickname()), "{actions:?}");
    // A later sighting under the new name is no new name change.
    core.handle(line("Guild > [VIP] Steve [Member]: hi"), now);
    let actions = core.handle(fetched(Fetch::Uuid("steve".into()), MOJANG_STEVE), now);
    assert!(officer_posts(&actions).is_empty(), "{actions:?}");
}

#[test]
fn a_name_change_seen_in_chat_tells_the_officers() {
    let (mut core, now) = ready_core_with(name_changed_settings(true));
    core.handle(line("Guild > [VIP] Steve [Member]: hi"), now);
    let actions = core.handle(fetched(Fetch::Uuid("steve".into()), MOJANG_STEVE), now);
    assert_eq!(
        officer_posts(&actions),
        [&name_change_notice()],
        "{actions:?}"
    );
    assert!(actions.contains(&saved_link()), "{actions:?}");
}

#[test]
fn an_unlinked_members_name_change_has_no_notice() {
    let (mut core, now) = connected_core_with(name_changed_settings(false));
    let actions = list_then_mojang(&mut core, now);
    assert!(
        actions
            .iter()
            .any(|action| matches!(action, Action::SaveSeen(seen) if seen.name == "Steve")),
        "{actions:?}"
    );
    assert!(officer_posts(&actions).is_empty(), "{actions:?}");
    assert!(
        !actions
            .iter()
            .any(|action| matches!(action, Action::SaveLinks(_) | Action::SyncRoles { .. })),
        "{actions:?}"
    );
}

#[test]
fn without_an_officer_channel_the_nickname_still_changes() {
    let (mut core, now) = connected_core_with(Settings {
        officer_channel: None,
        ..name_changed_settings(true)
    });
    let actions = list_then_mojang(&mut core, now);
    assert!(
        !actions
            .iter()
            .any(|action| matches!(action, Action::PostEmbeds { .. })),
        "{actions:?}"
    );
    assert!(actions.contains(&new_nickname()), "{actions:?}");
    assert!(actions.contains(&saved_link()), "{actions:?}");
}
