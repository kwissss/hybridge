use super::*;

pub(super) const VERIFIED: u64 = 31;
pub(super) const MEMBER: u64 = 32;
pub(super) const OFFICER: u64 = 33;
pub(super) const PLAIN: u64 = 34;
pub(super) const EVENTS: u64 = 35;
pub(super) const JOIN: u64 = 36;

pub(super) fn role(id: u64) -> NonZeroU64 {
    NonZeroU64::new(id).unwrap()
}

pub(super) fn synced_settings() -> (Settings, Kept) {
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

pub(super) fn sync(add: &[u64], remove: &[u64]) -> Action {
    Action::SyncRoles {
        channel: Some(GUILD_CHANNEL),
        member: role(7),
        add: add.iter().map(|&id| role(id)).collect(),
        remove: remove.iter().map(|&id| role(id)).collect(),
        nickname: Some("Steve".into()),
        roles_out_of_reach: Vec::new(),
        in_run: false,
    }
}

pub(super) fn account_lookup() -> Action {
    Action::Fetch(Fetch::UuidOfName("tidewaterrrrrrrr".into()))
}

// The format of the captured /g members output, with Steve added as an officer.
const MEMBERS: [&str; 11] = [
    "-----------------------------------------------------",
    "Guild Name: Quiet Harbor Lanterns",
    "",
    "                             -- Guild Master --",
    "[VIP+] TIDEWATERRRRRRRR ●  ",
    "",
    "                             -- Officer --",
    "[VIP] Steve ●  ",
    "Total Members: 2",
    "Online Members: 1",
    "-----------------------------------------------------",
];

// The member list went out with the login, and its answer syncs the linked members and shows
// the account in a guild. No login named the bridge account, so the member list asks Mojang for
// its UUID.
fn core_with_member_list() -> (Core, Instant) {
    let (mut core, now) = core_with_bot_access(synced_settings());
    let actions: Vec<Action> = MEMBERS
        .iter()
        .flat_map(|text| core.handle(line(text), now))
        .collect();
    assert_eq!(
        without_sends(without_saves(actions)),
        [
            sync(&[VERIFIED, MEMBER, OFFICER], &[PLAIN]),
            Action::SetAccountState(AccountState::Speaking),
            account_lookup(),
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
    let (mut core, now) = core_with_bot_access({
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
            roles_out_of_reach: Vec::new(),
            in_run: false,
        }),
        "{actions:?}"
    );
}

#[test]
fn before_the_member_list_only_the_verified_role_and_nickname_sync() {
    let (mut core, now) = core_with_bot_access(synced_settings());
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
            roles_out_of_reach: Vec::new(),
            in_run: false,
        }),
        "{actions:?}"
    );
    let (mut core, now) = core_with_bot_access(synced_settings());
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
            roles_out_of_reach: Vec::new(),
            in_run: false,
        }),
        "{actions:?}"
    );
}

#[test]
fn the_member_list_comes_again_after_six_hours_and_only_with_a_sync() {
    let (mut core, now) = core_with_member_list();
    guild_info_sent(&mut core, now);
    // The first list went out at the login, three seconds before `now`.
    let early = now + Duration::from_secs(6 * 3600 - 4);
    assert_eq!(sends(core.handle(Event::Tick, early)), []);
    let due = now + Duration::from_secs(6 * 3600 - 3);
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
    let (mut core, now) = core_with_bot_access(synced_settings());
    let actions = core.handle(line("[VIP] Steve joined the guild!"), now);
    assert!(actions.contains(&sync(&[VERIFIED], &[])), "{actions:?}");
}

#[test]
fn a_refused_member_list_keeps_the_old_one_and_tries_again() {
    let (mut core, now) = core_with_member_list();
    guild_info_sent(&mut core, now);
    let due = now + Duration::from_secs(6 * 3600 - 2);
    let mut sent = sends(core.handle(Event::Tick, due));
    sent.extend(sends(
        core.handle(Event::Tick, due + Duration::from_secs(1)),
    ));
    assert!(
        sent.contains(&Action::SendInGame("g members".into())),
        "{sent:?}"
    );
    let too_fast = || line(TOO_FAST);
    // The first refusal as too fast only sends the line again.
    assert_eq!(
        sends(core.handle(too_fast(), due + Duration::from_secs(1))),
        [Action::SendInGame("g members".into())]
    );
    let later = due + Duration::from_secs(2);
    let refused = core.handle(too_fast(), later);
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

// The read 6 hours after the first list goes out. The time returned is when Hypixel answers.
fn second_read_sent(core: &mut Core, now: Instant) -> Instant {
    guild_info_sent(core, now);
    let due = now + Duration::from_secs(6 * 3600 - 3);
    let mut sent = sends(core.handle(Event::Tick, due));
    sent.extend(sends(
        core.handle(Event::Tick, due + Duration::from_secs(1)),
    ));
    assert!(
        sent.contains(&Action::SendInGame("g members".into())),
        "{sent:?}"
    );
    due + Duration::from_secs(1)
}

// A member line that no longer parses, or that the framing dropped, leaves fewer names than
// the total. Such a list would look like a guild without Steve and take his roles.
#[test]
fn a_member_list_with_a_member_line_missing_keeps_the_old_one_and_tries_again() {
    let (mut core, now) = core_with_member_list();
    let answered = second_read_sent(&mut core, now);
    let cut: Vec<&str> = MEMBERS
        .into_iter()
        .filter(|text| *text != "[VIP] Steve ●  ")
        .collect();
    let actions: Vec<Action> = (cut.iter())
        .flat_map(|text| core.handle(line(text), answered))
        .collect();
    let logged = [
        "Guild Name: Quiet Harbor Lanterns",
        "-- Guild Master --",
        "[VIP+] TIDEWATERRRRRRRR ●",
        "-- Officer --",
        "Total Members: 2",
        "Online Members: 1",
    ];
    assert_eq!(
        without_sends(without_saves(actions)),
        [Action::LogCutList(logged.map(String::from).into())]
    );
    // Steve is still known as an officer, so his demotion still syncs.
    let demoted = core.handle(
        line("[VIP] Steve was demoted from Officer to Member"),
        answered,
    );
    assert_eq!(demoted[0], sync(&[VERIFIED, MEMBER, PLAIN], &[OFFICER]));
    let retry = answered + Duration::from_secs(60);
    let mut sent = sends(core.handle(Event::Tick, retry));
    sent.extend(sends(
        core.handle(Event::Tick, retry + Duration::from_secs(1)),
    ));
    assert!(
        sent.contains(&Action::SendInGame("g members".into())),
        "{sent:?}"
    );
    // The same cut list again logs nothing more.
    let again: Vec<Action> = (cut.iter())
        .flat_map(|text| core.handle(line(text), retry + Duration::from_secs(2)))
        .collect();
    assert_eq!(without_sends(without_saves(again)), []);
}

#[test]
fn a_whole_member_list_replaces_the_old_one() {
    let (mut core, now) = core_with_member_list();
    let answered = second_read_sent(&mut core, now);
    let demoted = MEMBERS.map(|text| match text {
        "                             -- Officer --" => "                             -- Member --",
        _ => text,
    });
    let actions: Vec<Action> = (demoted.iter())
        .flat_map(|text| core.handle(line(text), answered))
        .collect();
    assert_eq!(
        without_sends(without_saves(actions)),
        [sync(&[VERIFIED, MEMBER, PLAIN], &[OFFICER])]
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
            roles_out_of_reach: Vec::new(),
            in_run: false,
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
    let steps = [
        (Event::Tick, 0),
        (Event::Tick, 1),
        (line(REPEAT), 1),
        (Event::Tick, 2),
        (Event::Tick, 3),
    ];
    for (event, second) in steps {
        sent.extend(sends(
            core.handle(event, later + Duration::from_secs(second)),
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
    let (mut core, now) = core_with_bot_access((settings, kept));
    core.handle(Event::Tick, now);
    let actions: Vec<Action> = MEMBERS
        .iter()
        .flat_map(|text| core.handle(line(text), now))
        .collect();
    assert_eq!(
        without_sends(without_saves(actions)),
        [
            sync(&[VERIFIED, MEMBER, EVENTS, OFFICER], &[PLAIN]),
            Action::SetAccountState(AccountState::Speaking),
            account_lookup(),
        ]
    );
    let actions = core.handle(line("[VIP] Steve left the guild!"), now);
    assert_eq!(
        actions[0],
        sync(&[VERIFIED], &[MEMBER, EVENTS, OFFICER, PLAIN])
    );
}

pub(super) fn read_members(core: &mut Core, now: Instant) -> Vec<Action> {
    core.handle(Event::Tick, now);
    MEMBERS
        .iter()
        .flat_map(|text| core.handle(line(text), now))
        .collect()
}

pub(super) fn manage_roles(granted: bool) -> Event {
    bot_access(BotAccess {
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
    assert_eq!(
        without_sends(without_saves(actions)),
        [
            sync(&[], &[]),
            Action::SetAccountState(AccountState::Speaking),
            account_lookup(),
        ]
    );
    let page = super::panel::text(super::panel::panel_of(&core.handle(
        super::panel::member_press("open:roles", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    )));
    assert!(
        page.contains("> ⚠️ **Role sync is off** until the bot has Manage Roles."),
        "{page}"
    );
    let granted: Vec<Action> = core
        .handle(manage_roles(true), now)
        .into_iter()
        .filter(|action| matches!(action, Action::SyncRoles { .. }))
        .collect();
    assert_eq!(
        granted,
        [in_run(sync(&[VERIFIED, MEMBER, OFFICER], &[PLAIN]))]
    );
}

#[test]
fn a_role_dropped_without_manage_roles_leaves_once_the_bot_gets_it() {
    let (mut core, now) = connected_core_with(synced_settings());
    read_members(&mut core, now);
    core.handle(manage_roles(false), now);
    super::panel::open(&mut core, now);
    core.handle(
        super::panel::panel_press("set:discord.verified_role", &[], "b1"),
        now,
    );
    let granted: Vec<Action> = core
        .handle(manage_roles(true), now)
        .into_iter()
        .filter(|action| matches!(action, Action::SyncRoles { .. }))
        .collect();
    assert_eq!(
        granted,
        [in_run(sync(&[MEMBER, OFFICER], &[PLAIN, VERIFIED]))]
    );
}

// The bot with Manage Roles and its highest role at `top_role`, against roles at these
// positions.
pub(super) fn bot_role_at(top_role: i64, positions: &[(u64, i64)]) -> Event {
    bot_access(BotAccess {
        manage_roles: true,
        manage_nicknames: true,
        top_role,
        role_positions: (positions.iter())
            .map(|&(id, position)| (role(id), position))
            .collect(),
        ..BotAccess::default()
    })
}

const POSITIONS: [(u64, i64); 4] = [(VERIFIED, 5), (MEMBER, 6), (OFFICER, 25), (PLAIN, 30)];

#[test]
fn a_role_above_the_bot_waits_until_the_bot_moves_above_it() {
    let (mut core, now) = connected_core_with(synced_settings());
    core.handle(bot_role_at(20, &POSITIONS), now);
    let actions = without_sends(without_saves(read_members(&mut core, now)));
    assert!(
        actions.contains(&keeping_name(
            sync(&[VERIFIED, MEMBER], &[]),
            &[OFFICER, PLAIN]
        )),
        "{actions:?}"
    );
    let moved: Vec<Action> = core
        .handle(bot_role_at(40, &POSITIONS), now)
        .into_iter()
        .filter(|action| matches!(action, Action::SyncRoles { .. }))
        .collect();
    assert_eq!(
        moved,
        [in_run(sync(&[VERIFIED, MEMBER, OFFICER], &[PLAIN]))]
    );
}

// Discord refuses a role above the bot's, so a role that the bridge no longer manages stays on
// the members while it is above the bot's.
#[test]
fn a_dropped_role_above_the_bot_stays() {
    let (mut core, now) = connected_core_with(synced_settings());
    core.handle(
        bot_role_at(20, &[(VERIFIED, 25), (MEMBER, 7), (OFFICER, 5), (PLAIN, 6)]),
        now,
    );
    read_members(&mut core, now);
    super::panel::open(&mut core, now);
    let syncs: Vec<Action> = core
        .handle(
            super::panel::panel_press("set:discord.verified_role", &[], "b1"),
            now,
        )
        .into_iter()
        .filter(|action| matches!(action, Action::SyncRoles { .. }))
        .collect();
    assert_eq!(
        syncs,
        [in_run(keeping_name(
            sync(&[MEMBER, OFFICER], &[PLAIN]),
            &[VERIFIED]
        ))]
    );
}
