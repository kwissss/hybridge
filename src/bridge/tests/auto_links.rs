use super::link_members::server_member;
use super::*;

// Recorded from the Mojang and Hypixel APIs on 2026-11-29. The player names kwis. as its
// Discord account.
pub(super) const MOJANG_POLARBLUNK: &str = include_str!("fixtures/mojang_polarblunk.json");
pub(super) const HYPIXEL_PLAYER: &str = include_str!("fixtures/hypixel_player_polarblunk.json");

pub(super) const MOJANG_STEVE: &str = r#"{"id":"8667ba71b85a4004af54457a9734eed7","name":"Steve"}"#;

const VERIFIED: u64 = 31;

// The format of the captured /g members output, with two members on one line.
const MEMBERS: [&str; 8] = [
    "-----------------------------------------------------",
    "Guild Name: Quiet Harbor Lanterns",
    "",
    "                             -- Guild Master --",
    "[MVP+] PolarBlunk ●  [VIP] Steve ●  ",
    "Total Members: 2",
    "Online Members: 1",
    "-----------------------------------------------------",
];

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

// The directory knows both members, so the checks start at the Hypixel profile.
pub(super) fn auto_settings() -> (Settings, Kept) {
    (
        settings()
            .with_auto_link(true)
            .with_verified_role(Some(id(VERIFIED))),
        Kept {
            player_names: directory_knows(&["PolarBlunk", "Steve"]),
            ..guild_data_read()
        },
    )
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

// The search of a core that does not know the bridge's server yet.
pub(super) fn find(username: &str) -> Action {
    Action::FindMember {
        server: None,
        username: username.into(),
    }
}

// Only the fetches, without the role sync of linked members or the bridge account's standing.
pub(super) fn members(core: &mut Core, now: Instant) -> Vec<Action> {
    MEMBERS
        .iter()
        .flat_map(|text| core.handle(line(text), now))
        .filter(|action| matches!(action, Action::Fetch(_)))
        .collect()
}

// The member list went out with the login, and its answer starts the check of its first player.
pub(super) fn core_with_members(start: impl Start) -> (Core, Instant) {
    let (mut core, now) = connected_core_with(start);
    assert_eq!(
        members(&mut core, now),
        [Action::Fetch(Fetch::Player(POLARBLUNK))]
    );
    let later = guild_info_sent(&mut core, now);
    (core, later)
}

// PolarBlunk's profile names kwis., which the Discord search finds.
pub(super) fn core_with_auto_link() -> (Core, Instant) {
    let (mut core, now) = core_with_members(auto_settings());
    core.handle(fetched(Fetch::Player(POLARBLUNK), HYPIXEL_PLAYER), now);
    core.handle(found("kwis.", Some(9)), now);
    (core, now)
}

// The directory knows Steve but not PolarBlunk, whose name comes first in the list. PolarBlunk's
// check waits for Mojang's answer.
#[test]
fn a_known_member_is_checked_without_waiting_for_the_lookup_of_a_listed_name() {
    let (settings, _) = auto_settings();
    let kept = Kept {
        player_names: directory_knows(&["Steve"]),
        ..Kept::default()
    };
    let (mut core, now) = connected_core_with((settings, kept));
    core.handle(Event::Tick, now);
    assert_eq!(
        members(&mut core, now),
        [
            Action::Fetch(Fetch::UuidOfName("polarblunk".into())),
            Action::Fetch(Fetch::Player(STEVE)),
        ]
    );
    core.handle(fetched(Fetch::Player(STEVE), &named(None)), now);
    assert_eq!(
        without_saves(core.handle(
            fetched(Fetch::UuidOfName("polarblunk".into()), MOJANG_POLARBLUNK),
            now
        )),
        [Action::Fetch(Fetch::Player(POLARBLUNK))]
    );
}

#[test]
fn a_profile_that_names_a_member_links_them() {
    let (mut core, now) = core_with_members(auto_settings());
    assert_eq!(
        core.handle(fetched(Fetch::Player(POLARBLUNK), HYPIXEL_PLAYER), now),
        [find("kwis.")]
    );
    assert_eq!(
        core.handle(found("kwis.", Some(9)), now),
        [
            Action::Save(Part::Links(vec![link(9, "PolarBlunk")])),
            Action::SyncRoles(MemberSync {
                server: None,
                member: id(9),
                add: vec![id(VERIFIED)],
                remove: Vec::new(),
                nickname: None,
                roles_keeping_name: Vec::new(),
                in_run: false,
                reason: "PolarBlunk is Guild Master in the guild".into(),
            }),
            Action::LogPlayer(player_logs::linked(
                9,
                player_logs::named(POLARBLUNK, "PolarBlunk")
            )),
            audited(titled(
                "Auto-link",
                "<@9> is linked to PolarBlunk, because PolarBlunk's Hypixel profile names their Discord account.",
                GREEN,
                &[]
            )),
            Action::Save(Part::LinkNotices(vec![link(9, "PolarBlunk")])),
            Action::Fetch(Fetch::Player(STEVE)),
        ]
    );
}

// The kept server names itself, so auto-link and role sync need no guild channel. Before any
// server is known, a search would fail, so no profile is read for one.
#[test]
fn auto_link_and_role_sync_need_the_bridge_server_and_no_guild_channel() {
    let start = |bridge_server| {
        let (settings, kept) = auto_settings();
        let settings = settings.with_guild_channel(None);
        (
            settings,
            Kept {
                bridge_server,
                ..kept
            },
        )
    };
    let (mut core, now) = core_with_members(start(Some(SERVER)));
    assert_eq!(
        core.handle(fetched(Fetch::Player(POLARBLUNK), HYPIXEL_PLAYER), now),
        [Action::FindMember {
            server: Some(SERVER),
            username: "kwis.".into(),
        }]
    );
    let linked = core.handle(found("kwis.", Some(9)), now);
    let synced: Vec<_> = (linked.iter())
        .filter_map(|action| match action {
            Action::SyncRoles(MemberSync { server, member, .. }) => Some((*server, *member)),
            _ => None,
        })
        .collect();
    assert_eq!(synced, [(Some(SERVER), id(9))]);

    let (mut core, now) = connected_core_with(start(None));
    assert_eq!(members(&mut core, now), []);
}

#[test]
fn no_match_or_an_existing_link_moves_on_to_the_next_player() {
    let next = [Action::Fetch(Fetch::Player(STEVE))];
    // Each case: the Discord name on the profile, and the member that the search finds.
    let cases = [
        ("no Discord name", None, None),
        ("an old name with a tag", Some("Kwis#1234"), None),
        ("no such member", Some("kwis."), Some(None)),
        (
            "a member who is linked already",
            Some("kwis."),
            Some(Some(7)),
        ),
    ];
    for (name, discord, member) in cases {
        // Without role sync, the member list syncs nothing for Alex's link.
        let (mut core, now) = core_with_members({
            let (settings, kept) = auto_settings();
            (
                settings
                    .with_verified_role(None)
                    .with_guild_member_roles(Vec::new())
                    .with_rank_roles(Vec::new())
                    .with_sync_nicknames(false),
                Kept {
                    links: vec![link(7, "Alex")],
                    ..kept
                },
            )
        });
        let actions = core.handle(fetched(Fetch::Player(POLARBLUNK), &named(discord)), now);
        let actions = match member {
            None => actions,
            Some(member) => {
                assert_eq!(actions, [find("kwis.")], "{name}");
                core.handle(found("kwis.", member), now)
            }
        };
        assert_eq!(actions, next, "{name}");
    }
}

#[test]
fn a_checked_player_waits_a_day_for_the_next_check() {
    let (mut core, now) = core_with_members(auto_settings());
    core.handle(fetched(Fetch::Player(POLARBLUNK), &named(None)), now);
    assert_eq!(
        core.handle(fetched(Fetch::Player(STEVE), &named(None)), now),
        []
    );
    // The member list comes every six hours.
    let later = now + Duration::from_secs(6 * 3600);
    core.handle(Event::Tick, later);
    assert_eq!(members(&mut core, later), []);
    let next_day = now + Duration::from_secs(24 * 3600);
    core.handle(Event::Tick, next_day);
    assert_eq!(
        members(&mut core, next_day),
        [Action::Fetch(Fetch::Player(POLARBLUNK))]
    );
}

#[test]
fn a_refused_api_key_stops_the_checks() {
    let (mut core, now) = core_with_members(auto_settings());
    let refused = Event::Fetched(Fetched {
        fetch: Fetch::Player(POLARBLUNK),
        result: Ok(ApiResponse {
            status: 403,
            body: r#"{"success":false,"cause":"Invalid API key"}"#.into(),
            rate_limit: None,
            retry_after: None,
        }),
    });
    let actions = core.handle(refused, now);
    assert!(
        !actions
            .iter()
            .any(|action| matches!(action, Action::Fetch(_))),
        "{actions:?}"
    );
}

#[test]
fn a_new_guild_member_gets_checked() {
    let (mut core, now) = connected_core_with(auto_settings());
    let actions = core.handle(line("[VIP] Steve joined the guild!"), now);
    assert!(
        actions.contains(&Action::Fetch(Fetch::Player(STEVE))),
        "{actions:?}"
    );
}

#[test]
fn auto_link_needs_its_setting_and_the_api_key() {
    let cases = [
        ("on", auto_settings(), true),
        (
            "off",
            {
                let (settings, kept) = auto_settings();
                (settings.with_auto_link(false), kept)
            },
            false,
        ),
        (
            "without the API key",
            {
                let (settings, kept) = auto_settings();
                (settings.with_lookups(false), kept)
            },
            false,
        ),
    ];
    for (name, settings, checks) in cases {
        let (mut core, now) = connected_core_with(settings);
        core.handle(Event::Tick, now);
        let actions = members(&mut core, now);
        let checked = actions.contains(&Action::Fetch(Fetch::Player(POLARBLUNK)));
        assert_eq!(checked, checks, "{name}: {actions:?}");
    }
}

#[test]
fn auto_link_alone_reads_the_member_list_again_after_six_hours() {
    let (mut core, now) = connected_core_with(settings().with_auto_link(true));
    members(&mut core, now);
    core.handle(Event::Tick, now + Duration::from_secs(1));
    let later = now + Duration::from_secs(6 * 3600 + 1);
    assert_eq!(
        sends(core.handle(Event::Tick, later)),
        [Action::SendInGame("g members".into())]
    );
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

#[test]
fn turning_auto_link_off_stops_the_checks_in_the_queue() {
    let (mut core, now) = core_with_members(auto_settings());
    core.handle(
        Event::SlashCommand(SlashCommand {
            interaction: Interaction {
                id: id(900),
                token: "p1".into(),
            },
            name: CONFIG.into(),
            arguments: vec!["overview".into()],
            channel: OTHER_CHANNEL,
            user: id(3),
            author: super::user("Alice"),
            roles: vec![id(ADMIN_ROLE)],
            manager: false,
            server: Some(SERVER),
        }),
        now,
    );
    core.handle(
        Event::Press(Press {
            interaction: Interaction {
                id: id(901),
                token: "p2".into(),
            },
            kind: PressKind::Control,
            control: "cfg:900:toggle:discord.auto_link".into(),
            message: None,
            values: Vec::new(),
            bots: Vec::new(),
            user: id(3),
            name: "Alice".into(),
            avatar: super::panel::AVATAR.into(),
            roles: vec![id(ADMIN_ROLE)],
            manager: false,
            server: Some(SERVER),
        }),
        now,
    );
    let actions = core.handle(fetched(Fetch::Player(POLARBLUNK), HYPIXEL_PLAYER), now);
    assert!(!actions.contains(&find("kwis.")), "{actions:?}");
    assert!(
        !actions
            .iter()
            .any(|action| matches!(action, Action::Fetch(_))),
        "{actions:?}"
    );
}

#[test]
fn the_next_member_list_tries_a_refused_key_again() {
    let (mut core, now) = core_with_members(auto_settings());
    let refused = Event::Fetched(Fetched {
        fetch: Fetch::Player(POLARBLUNK),
        result: Ok(ApiResponse {
            status: 403,
            body: r#"{"success":false,"cause":"Invalid API key"}"#.into(),
            rate_limit: None,
            retry_after: None,
        }),
    });
    core.handle(refused, now);
    let later = now + Duration::from_secs(6 * 3600);
    core.handle(Event::Tick, later);
    assert_eq!(
        members(&mut core, later),
        [Action::Fetch(Fetch::Player(POLARBLUNK))]
    );
}

#[test]
fn the_bridge_account_is_never_auto_linked() {
    let (mut core, now) = connected_core_with(auto_settings());
    core.handle(account_login("PolarBlunk"), now);
    core.handle(Event::Tick, now);
    assert_eq!(
        members(&mut core, now),
        [Action::Fetch(Fetch::Player(STEVE))]
    );
}
