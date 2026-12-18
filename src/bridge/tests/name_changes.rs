use super::auto_links::{MOJANG_STEVE, STEVE, link};
use super::members_page::officer_opens;
use super::panel::{input, panel_of, text};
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
fn name_changed_settings(linked: bool) -> (Settings, Kept) {
    (
        Settings {
            sync_nicknames: true,
            ..settings()
        },
        Kept {
            links: if linked {
                vec![Link {
                    uuid: STEVE.into(),
                    ..link(MEMBER, "OldSteve")
                }]
            } else {
                Vec::new()
            },
            ..seen_members(&[(STEVE, "OldSteve", 1_690_000_000)])
        },
    )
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

fn saves_links(actions: &[Action]) -> bool {
    actions
        .iter()
        .any(|action| matches!(action, Action::Save(Part::Links(_))))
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
        listed.contains(&Action::Fetch(Fetch::UuidOfName("steve".into()))),
        "{listed:?}"
    );
    core.handle(
        fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE),
        now,
    )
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
fn a_linked_members_name_change_tells_the_officers_and_keeps_the_link() {
    let (mut core, now) = connected_core_with(name_changed_settings(true));
    let actions = list_then_mojang(&mut core, now);
    assert_eq!(
        officer_posts(&actions),
        [&name_change_notice()],
        "{actions:?}"
    );
    assert!(!saves_links(&actions), "{actions:?}");
    assert!(actions.contains(&new_nickname()), "{actions:?}");
    // A later sighting under the new name is no new name change.
    core.handle(line("Guild > [VIP] Steve [Member]: hi"), now);
    let actions = core.handle(
        fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE),
        now,
    );
    assert!(officer_posts(&actions).is_empty(), "{actions:?}");
}

#[test]
fn a_name_change_seen_in_chat_tells_the_officers() {
    let (mut core, now) = ready_core_with(name_changed_settings(true));
    core.handle(line("Guild > [VIP] Steve [Member]: hi"), now);
    let actions = core.handle(
        fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE),
        now,
    );
    assert_eq!(
        officer_posts(&actions),
        [&name_change_notice()],
        "{actions:?}"
    );
    assert!(!saves_links(&actions), "{actions:?}");
}

#[test]
fn an_unlinked_members_name_change_has_no_notice() {
    let (mut core, now) = connected_core_with(name_changed_settings(false));
    let actions = list_then_mojang(&mut core, now);
    assert!(
        actions.iter().any(
            |action| matches!(action, Action::Save(Part::PlayerNames(names)) if names[0].name == "Steve")
        ),
        "{actions:?}"
    );
    assert!(officer_posts(&actions).is_empty(), "{actions:?}");
    assert!(
        !actions.iter().any(|action| matches!(
            action,
            Action::Save(Part::Links(_)) | Action::SyncRoles { .. }
        )),
        "{actions:?}"
    );
}

#[test]
fn without_an_officer_channel_the_nickname_still_changes() {
    let (mut core, now) = connected_core_with({
        let (settings, kept) = name_changed_settings(true);
        (
            Settings {
                officer_channel: None,
                ..settings
            },
            kept,
        )
    });
    let actions = list_then_mojang(&mut core, now);
    assert!(
        !actions
            .iter()
            .any(|action| matches!(action, Action::PostEmbeds { .. })),
        "{actions:?}"
    );
    assert!(actions.contains(&new_nickname()), "{actions:?}");
}

// Another member's link to the old owner of the name Steve stays, and so does its role sync.
#[test]
fn a_name_change_replaces_no_other_link() {
    let other = Link {
        uuid: "01d5be0e01d5be0e01d5be0e01d5be0e".into(),
        ..link(8, "Steve")
    };
    let (mut core, now) = ready_core_with({
        let (settings, kept) = name_changed_settings(false);
        (
            settings,
            Kept {
                links: vec![
                    Link {
                        uuid: STEVE.into(),
                        ..link(MEMBER, "OldSteve")
                    },
                    other.clone(),
                ],
                ..kept
            },
        )
    });
    core.handle(line("Guild > [VIP] Steve [Member]: hi"), now);
    let actions = core.handle(
        fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE),
        now,
    );
    assert_eq!(
        officer_posts(&actions),
        [&name_change_notice()],
        "{actions:?}"
    );
    assert!(!saves_links(&actions), "{actions:?}");
    assert!(
        !actions
            .iter()
            .any(|action| matches!(action, Action::SyncRoles { member, .. } if member.get() == 8)),
        "{actions:?}"
    );
    // Steve's link is still the one member 7 made, and member 8 keeps theirs.
    let unlink = core.handle(line("Guild > [VIP] Steve [Member]: !unlink"), now);
    let saved = unlink.iter().find_map(|action| match action {
        Action::Save(Part::Links(links)) => Some(links.clone()),
        _ => None,
    });
    assert_eq!(saved, Some(vec![other]), "{unlink:?}");
}

// A ban holds only the UUID, so the new name shows on the Bans page and the member card without
// a rewrite of the ban.
#[test]
fn a_renamed_players_ban_shows_the_new_name() {
    let (settings, kept) = name_changed_settings(true);
    let (mut core, now) = connected_core_with((
        settings,
        Kept {
            bans: vec![super::bans::ban("griefing", None)],
            ..kept
        },
    ));
    let actions = list_then_mojang(&mut core, now);
    assert!(
        !actions
            .iter()
            .any(|action| matches!(action, Action::Save(Part::Bans(_)))),
        "{actions:?}"
    );
    core.handle(Event::Connected(Side::Discord), now);
    let page = core.handle(input("open:bans", &[], &[OFFICER_ROLE], false, "t1"), now);
    let shown = text(panel_of(&page));
    assert!(shown.contains("**Steve** · no end"), "{shown}");
    assert!(!shown.contains("OldSteve"), "{shown}");
    officer_opens(&mut core, now);
    let picked = core.handle(
        input(
            "cfg:900:members:card",
            &["Steve"],
            &[OFFICER_ROLE],
            false,
            "s1",
        ),
        now,
    );
    let [
        Action::Respond {
            response: Response::PrivateCard(card),
            ..
        },
    ] = picked.as_slice()
    else {
        panic!("{picked:?}");
    };
    assert!(card.sections[0].starts_with("## Steve\n"), "{card:?}");
    assert!(card.sections[1].starts_with("🚫 **Banned**"), "{card:?}");
}
