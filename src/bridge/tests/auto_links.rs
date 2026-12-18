use super::*;

// Recorded from the Mojang and Hypixel APIs on 2026-11-29. The player names kwis. as its
// Discord account.
pub(super) const MOJANG_POLARBLUNK: &str = include_str!("fixtures/mojang_polarblunk.json");
pub(super) const HYPIXEL_PLAYER: &str = include_str!("fixtures/hypixel_player_polarblunk.json");
pub(super) const POLARBLUNK: &str = "02dc5178f7ec425484011a57a7442a2f";

pub(super) const MOJANG_STEVE: &str = r#"{"id":"8667ba71b85a4004af54457a9734eed7","name":"Steve"}"#;
pub(super) const STEVE: &str = "8667ba71b85a4004af54457a9734eed7";

const VERIFIED: u64 = 31;

// The format of the captured /g members output, with two members on one line.
const MEMBERS: [&str; 8] = [
    "-----------------------------------------------------",
    "Guild Name: TEST Guild Pls Ignore",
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

// Mojang's UUID for Steve and PolarBlunk, and a made-up one for any other player.
pub(super) fn uuid_for(player: &str) -> String {
    match player {
        "Steve" => STEVE.into(),
        "PolarBlunk" => POLARBLUNK.into(),
        _ => {
            let hex: String = player.bytes().map(|byte| format!("{byte:02x}")).collect();
            format!("{hex:0>32}")
        }
    }
}

// The player directory stores Mojang's answer for Steve, 2 seconds after the wall clock started.
pub(super) fn steve_stored() -> Action {
    Action::Save(Part::PlayerNames(vec![PlayerName {
        uuid: STEVE.into(),
        name: "Steve".into(),
        at: wall(2),
    }]))
}

// Mojang's answer for the player, with the UUID of uuid_for.
pub(super) fn mojang(player: &str) -> Event {
    let body = format!(r#"{{"id":"{}","name":"{player}"}}"#, uuid_for(player));
    fetched(Fetch::UuidOfName(player.to_ascii_lowercase()), &body)
}

pub(super) fn link(discord: u64, minecraft: &str) -> Link {
    Link {
        discord: id(discord),
        uuid: uuid_for(minecraft),
        minecraft: minecraft.into(),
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

// The directory knows Steve, so only PolarBlunk's check asks Mojang.
pub(super) fn auto_settings() -> (Settings, Kept) {
    (
        Settings {
            auto_link: true,
            verified_role: Some(id(VERIFIED)),
            ..settings()
        },
        Kept {
            player_names: directory_knows(&["Steve"]),
            ..Kept::default()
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
    Event::MemberFound {
        username: username.into(),
        search: member.map_or(MemberSearch::NoMember, |member| {
            MemberSearch::Member(id(member))
        }),
    }
}

pub(super) fn find(username: &str) -> Action {
    Action::FindMember {
        channel: Some(GUILD_CHANNEL),
        username: username.into(),
    }
}

// Only the fetches, without the role sync of linked members.
fn members(core: &mut Core, now: Instant) -> Vec<Action> {
    MEMBERS
        .iter()
        .flat_map(|text| core.handle(line(text), now))
        .filter(|action| !matches!(action, Action::SyncRoles { .. }))
        .collect()
}

// The member list goes out after login, and its answer starts the check of its first player.
pub(super) fn core_with_members(start: impl Start) -> (Core, Instant) {
    let (mut core, now) = connected_core_with(start);
    assert_eq!(
        sends(core.handle(Event::Tick, now)),
        [Action::SendInGame("g members".into())]
    );
    assert_eq!(
        members(&mut core, now),
        [Action::Fetch(Fetch::UuidOfName("polarblunk".into()))]
    );
    (core, now)
}

// PolarBlunk's profile names kwis., which the Discord search finds.
pub(super) fn core_with_auto_link() -> (Core, Instant) {
    let (mut core, now) = core_with_members(auto_settings());
    core.handle(
        fetched(Fetch::UuidOfName("polarblunk".into()), MOJANG_POLARBLUNK),
        now,
    );
    core.handle(
        fetched(Fetch::Player(POLARBLUNK.into()), HYPIXEL_PLAYER),
        now,
    );
    core.handle(found("kwis.", Some(9)), now);
    (core, now)
}

#[test]
fn a_profile_that_names_a_member_links_them() {
    let (mut core, now) = core_with_members(auto_settings());
    assert_eq!(
        without_saves(core.handle(
            fetched(Fetch::UuidOfName("polarblunk".into()), MOJANG_POLARBLUNK),
            now
        )),
        [Action::Fetch(Fetch::Player(POLARBLUNK.into()))]
    );
    assert_eq!(
        core.handle(
            fetched(Fetch::Player(POLARBLUNK.into()), HYPIXEL_PLAYER),
            now
        ),
        [find("kwis.")]
    );
    assert_eq!(
        core.handle(found("kwis.", Some(9)), now),
        [
            Action::Save(Part::Links(vec![link(9, "PolarBlunk")])),
            Action::SyncRoles {
                channel: Some(GUILD_CHANNEL),
                member: id(9),
                add: vec![id(VERIFIED)],
                remove: Vec::new(),
                nickname: None,
            },
            Action::Audit {
                channel: Some(LOG_CHANNEL),
                embed: answer(
                    "Auto-link",
                    "<@9> is linked to PolarBlunk, because PolarBlunk's Hypixel profile names their Discord account.",
                    GREEN,
                ),
            },
            Action::Save(Part::LinkNotices(vec![link(9, "PolarBlunk")])),
            Action::Fetch(Fetch::Player(STEVE.into())),
        ]
    );
}

#[test]
fn no_match_or_an_existing_link_moves_on_to_the_next_player() {
    let next = [Action::Fetch(Fetch::Player(STEVE.into()))];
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
                Settings {
                    verified_role: None,
                    guild_member_role: None,
                    rank_roles: Vec::new(),
                    sync_nicknames: false,
                    ..settings
                },
                Kept {
                    links: vec![link(7, "Alex")],
                    ..kept
                },
            )
        });
        core.handle(
            fetched(Fetch::UuidOfName("polarblunk".into()), MOJANG_POLARBLUNK),
            now,
        );
        let actions = core.handle(
            fetched(Fetch::Player(POLARBLUNK.into()), &named(discord)),
            now,
        );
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
    core.handle(
        fetched(Fetch::UuidOfName("polarblunk".into()), MOJANG_POLARBLUNK),
        now,
    );
    core.handle(fetched(Fetch::Player(POLARBLUNK.into()), &named(None)), now);
    assert_eq!(
        core.handle(fetched(Fetch::Player(STEVE.into()), &named(None)), now),
        []
    );
    // The member list comes every six hours.
    let later = now + Duration::from_secs(6 * 3600);
    core.handle(Event::Tick, later);
    assert_eq!(members(&mut core, later), []);
    // The Mojang answer stays cached for days, so the check starts at the Hypixel profile.
    let next_day = now + Duration::from_secs(24 * 3600);
    core.handle(Event::Tick, next_day);
    assert_eq!(
        members(&mut core, next_day),
        [Action::Fetch(Fetch::Player(POLARBLUNK.into()))]
    );
}

#[test]
fn a_refused_api_key_stops_the_checks() {
    let (mut core, now) = core_with_members(auto_settings());
    core.handle(
        fetched(Fetch::UuidOfName("polarblunk".into()), MOJANG_POLARBLUNK),
        now,
    );
    let refused = Event::Fetched(Fetched {
        fetch: Fetch::Player(POLARBLUNK.into()),
        result: Ok(ApiResponse {
            status: 403,
            body: r#"{"success":false,"cause":"Invalid API key"}"#.into(),
            rate_limit: None,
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
        actions.contains(&Action::Fetch(Fetch::Player(STEVE.into()))),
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
                (
                    Settings {
                        auto_link: false,
                        ..settings
                    },
                    kept,
                )
            },
            false,
        ),
        (
            "without the API key",
            {
                let (settings, kept) = auto_settings();
                (
                    Settings {
                        lookups: false,
                        ..settings
                    },
                    kept,
                )
            },
            false,
        ),
    ];
    for (name, settings, checks) in cases {
        let (mut core, now) = connected_core_with(settings);
        core.handle(Event::Tick, now);
        let mut actions = members(&mut core, now);
        // The member list asks Mojang for each member's UUID either way.
        let mojang = fetched(Fetch::UuidOfName("polarblunk".into()), MOJANG_POLARBLUNK);
        actions.extend(core.handle(mojang, now));
        let checked = actions.contains(&Action::Fetch(Fetch::Player(POLARBLUNK.into())));
        assert_eq!(checked, checks, "{name}: {actions:?}");
    }
}

#[test]
fn auto_link_alone_asks_for_the_member_list() {
    let (mut core, now) = connected_core_with(Settings {
        auto_link: true,
        ..settings()
    });
    assert_eq!(
        sends(core.handle(Event::Tick, now)),
        [Action::SendInGame("g members".into())]
    );
}

pub(super) fn press(button: &str, user: u64) -> Event {
    Event::ButtonPress(ButtonPress {
        interaction: interaction("b1"),
        button: button.into(),
        user: id(user),
        author: super::user("Alice"),
        roles: Vec::new(),
    })
}

fn saves_links(actions: &[Action]) -> bool {
    actions
        .iter()
        .any(|action| matches!(action, Action::Save(Part::Links(_))))
}

// The member list of a later day, whose check of PolarBlunk starts at the Hypixel profile,
// because the Mojang answer stays cached for days.
fn check_on_day(core: &mut Core, start: Instant, day: u64, discord: Option<&str>) -> Vec<Action> {
    let at = start + Duration::from_secs(day * 25 * 3600);
    core.handle(Event::Tick, at);
    assert_eq!(
        members(core, at),
        [Action::Fetch(Fetch::Player(POLARBLUNK.into()))],
        "day {day}"
    );
    core.handle(
        fetched(Fetch::Player(POLARBLUNK.into()), &named(discord)),
        at,
    )
}

#[test]
fn an_unlinked_auto_link_comes_back_only_after_the_profile_changes() {
    // With Steve linked, each day checks only PolarBlunk.
    let (mut core, now) = core_with_members({
        let (settings, kept) = auto_settings();
        (
            settings,
            Kept {
                links: vec![link(5, "Steve")],
                ..kept
            },
        )
    });
    core.handle(
        fetched(Fetch::UuidOfName("polarblunk".into()), MOJANG_POLARBLUNK),
        now,
    );
    core.handle(
        fetched(Fetch::Player(POLARBLUNK.into()), HYPIXEL_PLAYER),
        now,
    );
    core.handle(found("kwis.", Some(9)), now);
    let unlinked = core.handle(press("unlink:9", 9), now);
    assert!(saves_links(&unlinked), "{unlinked:?}");
    // The first check learns that the refusal is about kwis.
    assert_eq!(
        check_on_day(&mut core, now, 1, Some("kwis.")),
        [find("kwis.")]
    );
    let actions = core.handle(found("kwis.", Some(9)), now);
    assert!(!saves_links(&actions), "{actions:?}");
    assert!(
        actions.contains(&Action::Save(Part::LinkRefusals(vec![Refusal {
            uuid: POLARBLUNK.into(),
            member: id(9),
            named: Some("kwis.".into()),
        }]))),
        "{actions:?}"
    );
    // The same name needs no search at all.
    let same = check_on_day(&mut core, now, 2, Some("kwis."));
    assert!(!same.contains(&find("kwis.")), "{same:?}");
    // Another name ends the refusal, so a later return to kwis. links again.
    let other = check_on_day(&mut core, now, 3, Some("polar"));
    assert!(
        other.contains(&Action::Save(Part::LinkRefusals(Vec::new()))),
        "{other:?}"
    );
    assert!(other.contains(&find("polar")), "{other:?}");
    core.handle(found("polar", None), now);
    assert_eq!(
        check_on_day(&mut core, now, 4, Some("kwis.")),
        [find("kwis.")]
    );
    let relinked = core.handle(found("kwis.", Some(9)), now);
    assert!(saves_links(&relinked), "{relinked:?}");
}

#[test]
fn turning_auto_link_off_stops_the_checks_in_the_queue() {
    let (mut core, now) = core_with_members(auto_settings());
    core.handle(
        Event::PanelInput(PanelInput {
            interaction: Interaction {
                id: id(900),
                token: "p1".into(),
            },
            control: "open:overview".into(),
            values: Vec::new(),
            user: id(3),
            name: "Alice".into(),
            roles: vec![id(ADMIN_ROLE)],
            manager: false,
        }),
        now,
    );
    core.handle(
        Event::PanelInput(PanelInput {
            interaction: Interaction {
                id: id(901),
                token: "p2".into(),
            },
            control: "cfg:900:toggle:discord.auto_link".into(),
            values: Vec::new(),
            user: id(3),
            name: "Alice".into(),
            roles: vec![id(ADMIN_ROLE)],
            manager: false,
        }),
        now,
    );
    core.handle(
        fetched(Fetch::UuidOfName("polarblunk".into()), MOJANG_POLARBLUNK),
        now,
    );
    let actions = core.handle(
        fetched(Fetch::Player(POLARBLUNK.into()), HYPIXEL_PLAYER),
        now,
    );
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
    core.handle(
        fetched(Fetch::UuidOfName("polarblunk".into()), MOJANG_POLARBLUNK),
        now,
    );
    let refused = Event::Fetched(Fetched {
        fetch: Fetch::Player(POLARBLUNK.into()),
        result: Ok(ApiResponse {
            status: 403,
            body: r#"{"success":false,"cause":"Invalid API key"}"#.into(),
            rate_limit: None,
        }),
    });
    core.handle(refused, now);
    let later = now + Duration::from_secs(6 * 3600);
    core.handle(Event::Tick, later);
    assert_eq!(
        members(&mut core, later),
        [Action::Fetch(Fetch::Player(POLARBLUNK.into()))]
    );
}

#[test]
fn the_bridge_account_is_never_auto_linked() {
    let (mut core, now) = connected_core_with(auto_settings());
    core.handle(Event::BridgeAccount("PolarBlunk".into()), now);
    core.handle(Event::Tick, now);
    assert_eq!(
        members(&mut core, now),
        [Action::Fetch(Fetch::Player(STEVE.into()))]
    );
}

#[test]
fn a_failed_search_keeps_the_refusal() {
    let (mut core, now) = core_with_members({
        let (settings, kept) = auto_settings();
        (
            settings,
            Kept {
                links: vec![link(5, "Steve")],
                ..kept
            },
        )
    });
    core.handle(
        fetched(Fetch::UuidOfName("polarblunk".into()), MOJANG_POLARBLUNK),
        now,
    );
    core.handle(
        fetched(Fetch::Player(POLARBLUNK.into()), HYPIXEL_PLAYER),
        now,
    );
    core.handle(found("kwis.", Some(9)), now);
    core.handle(press("unlink:9", 9), now);
    assert_eq!(
        check_on_day(&mut core, now, 1, Some("kwis.")),
        [find("kwis.")]
    );
    let failed = Event::MemberFound {
        username: "kwis.".into(),
        search: MemberSearch::Failed,
    };
    assert_eq!(core.handle(failed, now), []);
    // The next check still knows the refusal, so the same member is not linked again.
    assert_eq!(
        check_on_day(&mut core, now, 2, Some("kwis.")),
        [find("kwis.")]
    );
    let actions = core.handle(found("kwis.", Some(9)), now);
    assert!(!saves_links(&actions), "{actions:?}");
}
