use super::*;

const VERIFIED: u64 = 31;
const MEMBER: u64 = 32;
const OFFICER: u64 = 33;
const PLAIN: u64 = 34;
const EVENTS: u64 = 35;
const JOIN: u64 = 36;

fn role(id: u64) -> NonZeroU64 {
    NonZeroU64::new(id).unwrap()
}

fn synced_settings() -> (Settings, Kept) {
    (
        settings()
            .with_verified_role(Some(role(VERIFIED)))
            .with_guild_member_roles(vec![role(MEMBER)])
            .with_rank_roles(vec![
                ("Officer".into(), role(OFFICER)),
                ("Member".into(), role(PLAIN)),
            ])
            .with_sync_nicknames(true),
        Kept {
            links: vec![super::auto_links::link(7, "Steve")],
            player_names: super::auto_links::directory_knows(&["Steve"]),
            ..Kept::default()
        },
    )
}

fn sync(add: &[u64], remove: &[u64]) -> Action {
    Action::SyncRoles {
        channel: Some(GUILD_CHANNEL),
        member: role(7),
        add: add.iter().map(|&id| role(id)).collect(),
        remove: remove.iter().map(|&id| role(id)).collect(),
        nickname: Some("Steve".into()),
    }
}

fn account_lookup() -> Action {
    Action::Fetch(Fetch::UuidOfName("kristiaaaaaaaaan".into()))
}

// The format of the captured /g members output, with Steve added as an officer.
const MEMBERS: [&str; 11] = [
    "-----------------------------------------------------",
    "Guild Name: TEST Guild Pls Ignore",
    "",
    "                             -- Guild Master --",
    "[VIP+] KRISTIAAAAAAAAAN ●  ",
    "",
    "                             -- Officer --",
    "[VIP] Steve ●  ",
    "Total Members: 2",
    "Online Members: 1",
    "-----------------------------------------------------",
];

// The member list goes out after login, and its answer syncs the linked members. No login
// named the bridge account, so the member list asks Mojang for its UUID.
fn core_with_member_list() -> (Core, Instant) {
    let (mut core, now) = connected_core_with(synced_settings());
    let sent = sends(core.handle(Event::Tick, now));
    assert_eq!(sent, [Action::SendInGame("g members".into())]);
    let actions: Vec<Action> = MEMBERS
        .iter()
        .flat_map(|text| core.handle(line(text), now))
        .collect();
    assert_eq!(
        actions,
        [
            account_lookup(),
            sync(&[VERIFIED, MEMBER, OFFICER], &[PLAIN])
        ]
    );
    (core, now)
}

#[test]
fn the_member_list_sets_member_and_rank_roles() {
    core_with_member_list();
}

#[test]
fn rank_changes_and_leaves_update_the_roles() {
    let (mut core, now) = core_with_member_list();
    assert_eq!(
        core.handle(line("[VIP] Steve was demoted from Officer to Member"), now),
        [
            sync(&[VERIFIED, MEMBER, PLAIN], &[OFFICER]),
            card_to(
                GUILD_CHANNEL,
                notification("[VIP] Steve was demoted from Officer to Member", RED)
            ),
        ]
    );
    let actions = core.handle(line("[VIP] Steve left the guild!"), now);
    assert_eq!(actions[0], sync(&[VERIFIED], &[MEMBER, OFFICER, PLAIN]));
}

// The roles follow the link's UUID, so a promotion of a player whom the directory does not
// know waits for Mojang.
#[test]
fn a_rank_change_of_an_unknown_player_syncs_once_mojang_names_them() {
    let (mut core, now) = connected_core_with({
        let (settings, kept) = synced_settings();
        (
            settings,
            Kept {
                links: vec![
                    super::auto_links::link(7, "Steve"),
                    super::auto_links::link(8, "Alex"),
                ],
                ..kept
            },
        )
    });
    core.handle(Event::Tick, now);
    for text in MEMBERS {
        core.handle(line(text), now);
    }
    let promoted = "[VIP] Alex was promoted from Member to Officer";
    let actions = core.handle(line(promoted), now);
    assert!(
        actions.contains(&Action::Fetch(Fetch::UuidOfName("alex".into()))),
        "{actions:?}"
    );
    let actions = core.handle(super::auto_links::mojang("Alex"), now);
    assert!(
        actions.contains(&Action::SyncRoles {
            channel: Some(GUILD_CHANNEL),
            member: role(8),
            add: [VERIFIED, MEMBER, OFFICER].map(role).to_vec(),
            remove: vec![role(PLAIN)],
            nickname: Some("Alex".into()),
        }),
        "{actions:?}"
    );
}

#[test]
fn before_the_member_list_only_the_verified_role_and_nickname_sync() {
    let (mut core, now) = connected_core_with(synced_settings());
    let mut event = slash("unlink", 7, "t1");
    if let Event::SlashCommand(slash) = &mut event {
        slash.arguments = vec![String::new()];
    }
    let actions = core.handle(event, now);
    assert!(
        actions.contains(&Action::SyncRoles {
            channel: Some(GUILD_CHANNEL),
            member: role(7),
            add: Vec::new(),
            remove: [VERIFIED, MEMBER, OFFICER, PLAIN].map(role).to_vec(),
            nickname: None,
        }),
        "{actions:?}"
    );
    let (mut core, now) = connected_core_with(synced_settings());
    let mut link = slash("link", 8, "t2");
    if let Event::SlashCommand(slash) = &mut link {
        slash.arguments = vec![String::new()];
    }
    let reply = without_sends(core.handle(link, now));
    let [
        Action::Respond {
            response: Response::Card(card) | Response::PrivateCard(card),
            ..
        },
    ] = reply.as_slice()
    else {
        panic!("{reply:?}");
    };
    let start = card_text(card).find("!link ").unwrap() + 6;
    let code = &card_text(card)[start..start + 6];
    core.handle(
        line(&format!("Guild > [VIP] Alex [Member]: !link {code}")),
        now,
    );
    let actions = core.handle(super::auto_links::mojang("Alex"), now);
    assert!(
        actions.contains(&Action::SyncRoles {
            channel: Some(GUILD_CHANNEL),
            member: role(8),
            add: vec![role(VERIFIED)],
            remove: Vec::new(),
            nickname: Some("Alex".into()),
        }),
        "{actions:?}"
    );
}

#[test]
fn the_member_list_comes_again_after_six_hours_and_only_with_a_sync() {
    let (mut core, now) = core_with_member_list();
    // The first list went out at the login, two seconds before `now`.
    let early = now + Duration::from_secs(6 * 3600 - 3);
    assert_eq!(sends(core.handle(Event::Tick, early)), []);
    let due = now + Duration::from_secs(6 * 3600 - 2);
    let mut sent = sends(core.handle(Event::Tick, due));
    sent.extend(sends(
        core.handle(Event::Tick, due + Duration::from_secs(1)),
    ));
    assert!(
        sent.contains(&Action::SendInGame("g members".into())),
        "{sent:?}"
    );

    let (mut core, now) = connected_core();
    assert_eq!(sends(core.handle(Event::Tick, now)), []);
}

#[test]
fn a_join_before_the_member_list_keeps_the_guild_member_roles_as_they_are() {
    let (mut core, now) = connected_core_with(synced_settings());
    let actions = core.handle(line("[VIP] Steve joined the guild!"), now);
    assert!(actions.contains(&sync(&[VERIFIED], &[])), "{actions:?}");
}

#[test]
fn a_refused_member_list_keeps_the_old_one_and_tries_again() {
    let (mut core, now) = core_with_member_list();
    let due = now + Duration::from_secs(6 * 3600 - 2);
    let mut sent = sends(core.handle(Event::Tick, due));
    sent.extend(sends(
        core.handle(Event::Tick, due + Duration::from_secs(1)),
    ));
    assert!(
        sent.contains(&Action::SendInGame("g members".into())),
        "{sent:?}"
    );
    let later = due + Duration::from_secs(1);
    let refused = core.handle(line("You are sending commands too fast!"), later);
    assert!(
        !refused
            .iter()
            .any(|action| matches!(action, Action::SyncRoles { .. })),
        "{refused:?}"
    );
    // Steve is still known as an officer, so his demotion still syncs.
    let actions = core.handle(
        line("[VIP] Steve was demoted from Officer to Member"),
        later,
    );
    assert_eq!(actions[0], sync(&[VERIFIED, MEMBER, PLAIN], &[OFFICER]));
    let retry = later + Duration::from_secs(60);
    let mut sent = sends(core.handle(Event::Tick, retry));
    sent.extend(sends(
        core.handle(Event::Tick, retry + Duration::from_secs(1)),
    ));
    assert!(
        sent.contains(&Action::SendInGame("g members".into())),
        "{sent:?}"
    );
}

#[test]
fn a_replaced_link_takes_the_roles_of_the_old_member() {
    let (mut core, now) = core_with_member_list();
    let mut link = slash("link", 8, "t2");
    if let Event::SlashCommand(slash) = &mut link {
        slash.arguments = vec![String::new()];
    }
    let reply = without_sends(core.handle(link, now));
    let [
        Action::Respond {
            response: Response::Card(card) | Response::PrivateCard(card),
            ..
        },
    ] = reply.as_slice()
    else {
        panic!("{reply:?}");
    };
    let start = card_text(card).find("!link ").unwrap() + 6;
    let code = card_text(card)[start..start + 6].to_string();
    // The player directory knows Steve, so the code links at once.
    let actions = core.handle(
        line(&format!("Guild > [VIP] Steve [Officer]: !link {code}")),
        now,
    );
    assert!(
        actions.contains(&Action::SyncRoles {
            channel: Some(GUILD_CHANNEL),
            member: role(7),
            add: Vec::new(),
            remove: [VERIFIED, MEMBER, OFFICER, PLAIN].map(role).to_vec(),
            nickname: None,
        }),
        "{actions:?}"
    );
}

#[test]
fn a_reconnect_reads_the_member_list_again() {
    let (mut core, now) = core_with_member_list();
    let later = now + Duration::from_secs(3600);
    core.handle(Event::Disconnected(Side::Minecraft), later);
    core.handle(Event::Connected(Side::Minecraft), later);
    let mut sent = Vec::new();
    for second in 0..4 {
        sent.extend(sends(
            core.handle(Event::Tick, later + Duration::from_secs(second)),
        ));
    }
    assert!(
        sent.contains(&Action::SendInGame("g members".into())),
        "{sent:?}"
    );
}

#[test]
fn every_guild_member_role_is_given_in_the_guild_and_taken_on_leaving() {
    let (settings, kept) = synced_settings();
    let settings = settings.with_guild_member_roles(vec![role(MEMBER), role(EVENTS)]);
    let (mut core, now) = connected_core_with((settings, kept));
    core.handle(Event::Tick, now);
    let actions: Vec<Action> = MEMBERS
        .iter()
        .flat_map(|text| core.handle(line(text), now))
        .collect();
    assert_eq!(
        actions,
        [
            account_lookup(),
            sync(&[VERIFIED, MEMBER, EVENTS, OFFICER], &[PLAIN])
        ]
    );
    let actions = core.handle(line("[VIP] Steve left the guild!"), now);
    assert_eq!(
        actions[0],
        sync(&[VERIFIED], &[MEMBER, EVENTS, OFFICER, PLAIN])
    );
}

fn join_role_settings(given: Vec<(PlayerUuid, NonZeroU64)>) -> (Settings, Kept) {
    let (settings, kept) = synced_settings();
    (
        settings.with_join_roles(vec![role(EVENTS), role(JOIN)]),
        Kept {
            given_join_roles: given,
            ..kept
        },
    )
}

fn given(roles: &[u64]) -> Action {
    let steve = STEVE;
    Action::Save(Part::GivenJoinRoles(
        roles.iter().map(|&id| (steve, role(id))).collect(),
    ))
}

fn read_members(core: &mut Core, now: Instant) -> Vec<Action> {
    core.handle(Event::Tick, now);
    MEMBERS
        .iter()
        .flat_map(|text| core.handle(line(text), now))
        .collect()
}

#[test]
fn join_roles_are_given_once_and_taken_when_the_member_leaves() {
    let (mut core, now) = connected_core_with(join_role_settings(Vec::new()));
    assert_eq!(
        read_members(&mut core, now),
        [
            account_lookup(),
            sync(&[VERIFIED, MEMBER, OFFICER, EVENTS, JOIN], &[PLAIN]),
            given(&[EVENTS, JOIN]),
        ]
    );
    // Steve took a join role off, which the bridge does not give back.
    let actions = core.handle(line("[VIP] Steve was demoted from Officer to Member"), now);
    assert_eq!(actions[0], sync(&[VERIFIED, MEMBER, PLAIN], &[OFFICER]));
    let actions = core.handle(line("[VIP] Steve left the guild!"), now);
    assert_eq!(
        actions[..2],
        [
            sync(&[VERIFIED], &[MEMBER, OFFICER, PLAIN, EVENTS, JOIN]),
            given(&[]),
        ]
    );
    let actions = core.handle(line("[VIP] Steve joined the guild!"), now);
    assert_eq!(
        actions[..2],
        [
            sync(&[VERIFIED, MEMBER, EVENTS, JOIN], &[OFFICER, PLAIN]),
            given(&[EVENTS, JOIN]),
        ]
    );
}

#[test]
fn join_roles_given_before_a_restart_are_not_given_again() {
    let steve = STEVE;
    let (mut core, now) = connected_core_with(join_role_settings(vec![(steve, role(EVENTS))]));
    assert_eq!(
        read_members(&mut core, now),
        [
            account_lookup(),
            sync(&[VERIFIED, MEMBER, OFFICER, JOIN], &[PLAIN]),
            given(&[EVENTS, JOIN]),
        ]
    );
}

fn link_code(core: &mut Core, member: u64, now: Instant) -> String {
    let mut link = slash("link", member, "t2");
    if let Event::SlashCommand(slash) = &mut link {
        slash.arguments = vec![String::new()];
    }
    let reply = without_sends(core.handle(link, now));
    let [
        Action::Respond {
            response: Response::Card(card) | Response::PrivateCard(card),
            ..
        },
    ] = reply.as_slice()
    else {
        panic!("{reply:?}");
    };
    let start = card_text(card).find("!link ").unwrap() + 6;
    card_text(card)[start..start + 6].to_string()
}

// The UUID's join roles move with its link to another Discord member.
#[test]
fn a_member_who_links_in_the_guild_gets_the_join_roles() {
    let (mut core, now) = connected_core_with(join_role_settings(Vec::new()));
    read_members(&mut core, now);
    let code = link_code(&mut core, 8, now);
    let actions = core.handle(
        line(&format!("Guild > [VIP] Steve [Officer]: !link {code}")),
        now,
    );
    assert!(actions.contains(&given(&[EVENTS, JOIN])), "{actions:?}");
    let syncs: Vec<Action> = without_saves(actions)
        .into_iter()
        .filter(|action| matches!(action, Action::SyncRoles { .. }))
        .collect();
    assert_eq!(
        syncs,
        [
            Action::SyncRoles {
                channel: Some(GUILD_CHANNEL),
                member: role(7),
                add: Vec::new(),
                remove: [VERIFIED, MEMBER, OFFICER, PLAIN, EVENTS, JOIN]
                    .map(role)
                    .to_vec(),
                nickname: None,
            },
            Action::SyncRoles {
                channel: Some(GUILD_CHANNEL),
                member: role(8),
                add: [VERIFIED, MEMBER, OFFICER, EVENTS, JOIN].map(role).to_vec(),
                remove: vec![role(PLAIN)],
                nickname: Some("Steve".into()),
            },
        ]
    );
}

#[test]
fn an_unlink_takes_the_join_roles_and_forgets_them() {
    let (mut core, now) = connected_core_with(join_role_settings(Vec::new()));
    read_members(&mut core, now);
    let mut unlink = slash("unlink", 7, "t1");
    if let Event::SlashCommand(slash) = &mut unlink {
        slash.arguments = vec![String::new()];
    }
    let actions = core.handle(unlink, now);
    assert!(
        actions.contains(&Action::SyncRoles {
            channel: Some(GUILD_CHANNEL),
            member: role(7),
            add: Vec::new(),
            remove: [VERIFIED, MEMBER, OFFICER, PLAIN, EVENTS, JOIN]
                .map(role)
                .to_vec(),
            nickname: None,
        }),
        "{actions:?}"
    );
    assert!(actions.contains(&given(&[])), "{actions:?}");
}

#[test]
fn join_roles_set_in_the_panel_go_to_linked_members_in_the_guild() {
    let (mut core, now) = connected_core_with(synced_settings());
    read_members(&mut core, now);
    super::panel::open(&mut core, now);
    let actions = core.handle(
        super::panel::click("set:discord.join_roles", &["36"], "b1"),
        now,
    );
    assert!(
        actions.contains(&sync(&[VERIFIED, MEMBER, OFFICER, JOIN], &[PLAIN])),
        "{actions:?}"
    );
    assert!(actions.contains(&given(&[JOIN])), "{actions:?}");
}

fn manage_roles(granted: bool) -> Event {
    Event::BotAccess(BotAccess {
        manage_roles: granted,
        manage_nicknames: true,
        ..BotAccess::default()
    })
}

#[test]
fn without_manage_roles_no_role_changes_until_the_bot_gets_it() {
    let (mut core, now) = connected_core_with(synced_settings());
    core.handle(manage_roles(false), now);
    let actions: Vec<Action> = MEMBERS
        .iter()
        .flat_map(|text| core.handle(line(text), now))
        .collect();
    assert_eq!(actions, [account_lookup(), sync(&[], &[])]);
    let page = super::panel::text(super::panel::panel_of(&core.handle(
        super::panel::input("open:roles", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    )));
    assert!(
        page.contains("Give the bot Manage Roles to turn on role sync."),
        "{page}"
    );
    let granted: Vec<Action> = core
        .handle(manage_roles(true), now)
        .into_iter()
        .filter(|action| matches!(action, Action::SyncRoles { .. }))
        .collect();
    assert_eq!(granted, [sync(&[VERIFIED, MEMBER, OFFICER], &[PLAIN])]);
}

#[test]
fn a_member_who_unlinks_without_manage_roles_loses_the_roles_once_the_bot_gets_it() {
    let given_before = vec![(STEVE, role(EVENTS)), (STEVE, role(JOIN))];
    let (mut core, now) = connected_core_with(join_role_settings(given_before));
    core.handle(manage_roles(false), now);
    read_members(&mut core, now);
    let mut unlink = slash("unlink", 7, "t1");
    if let Event::SlashCommand(slash) = &mut unlink {
        slash.arguments = vec![String::new()];
    }
    let mut actions = core.handle(unlink, now);
    assert!(
        !actions
            .iter()
            .any(|action| matches!(action, Action::SyncRoles { .. })),
        "{actions:?}"
    );
    actions.extend(core.handle(manage_roles(true), now));
    let syncs: Vec<&Action> = actions
        .iter()
        .filter(|action| matches!(action, Action::SyncRoles { .. }))
        .collect();
    assert_eq!(
        syncs,
        [&Action::SyncRoles {
            channel: Some(GUILD_CHANNEL),
            member: role(7),
            add: Vec::new(),
            remove: [VERIFIED, MEMBER, OFFICER, PLAIN, EVENTS, JOIN]
                .map(role)
                .to_vec(),
            nickname: None,
        }]
    );
    assert!(actions.contains(&given(&[])), "{actions:?}");
}

#[test]
fn a_role_dropped_without_manage_roles_leaves_once_the_bot_gets_it() {
    let (mut core, now) = connected_core_with(synced_settings());
    read_members(&mut core, now);
    core.handle(manage_roles(false), now);
    super::panel::open(&mut core, now);
    core.handle(
        super::panel::click("set:discord.verified_role", &[], "b1"),
        now,
    );
    let granted: Vec<Action> = core
        .handle(manage_roles(true), now)
        .into_iter()
        .filter(|action| matches!(action, Action::SyncRoles { .. }))
        .collect();
    assert_eq!(granted, [sync(&[MEMBER, OFFICER], &[PLAIN, VERIFIED])]);
}
