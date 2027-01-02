use super::full_syncs::read_of;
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
            links: vec![super::player_links::link(7, "Steve")],
            player_names: super::player_links::directory_knows(&["Steve"]),
            ..Kept::default()
        },
    )
}

pub(super) fn sync(add: &[u64], remove: &[u64], reason: &str) -> Action {
    Action::SyncRoles(MemberSync {
        server: Some(SERVER),
        member: role(7),
        add: add.iter().map(|&id| role(id)).collect(),
        remove: remove.iter().map(|&id| role(id)).collect(),
        nickname: Some("Steve".into()),
        roles_keeping_name: Vec::new(),
        in_run: false,
        reason: reason.into(),
    })
}

pub(super) fn account_lookup() -> Action {
    Action::Fetch(Fetch::UuidOfName("tidewaterrrrrrrr".into()))
}

// The format of the captured /g members output, with Steve added as an officer.
pub(super) const MEMBERS: [&str; 11] = [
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
pub(super) fn core_with_member_list() -> (Core, Instant) {
    let (mut core, now) = core_with_bot_access(synced_settings());
    let actions: Vec<Action> = MEMBERS
        .iter()
        .flat_map(|text| core.handle(line(text), now))
        .collect();
    assert_eq!(
        without_sends(without_saves(actions)),
        [
            read_of(&[7]),
            sync(
                &[VERIFIED, MEMBER, OFFICER],
                &[PLAIN],
                "Steve is Officer in the guild"
            ),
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
        without_saves(core.handle(line("[VIP] Steve was demoted from Officer to Member"), now)),
        [
            sync(
                &[VERIFIED, MEMBER, PLAIN],
                &[OFFICER],
                "Steve is Member in the guild"
            ),
            card_to(
                GUILD_CHANNEL,
                guild_notifications::notification_text(
                    "**[VIP] Steve** was demoted from Officer to Member",
                    RED
                )
            ),
        ]
    );
    let actions = core.handle(line("[VIP] Steve left the guild!"), now);
    assert_eq!(
        actions[0],
        sync(
            &[VERIFIED],
            &[MEMBER, OFFICER, PLAIN],
            "Steve isn't in the guild"
        )
    );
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
                    super::player_links::link(7, "Steve"),
                    super::player_links::link(8, "Alex"),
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
    let actions = core.handle(super::player_links::mojang("Alex"), now);
    assert!(
        actions.contains(&Action::SyncRoles(MemberSync {
            server: Some(SERVER),
            member: role(8),
            add: [VERIFIED, MEMBER, OFFICER].map(role).to_vec(),
            remove: vec![role(PLAIN)],
            nickname: Some("Alex".into()),
            roles_keeping_name: Vec::new(),
            in_run: false,
            reason: "Alex is Officer in the guild".into(),
        })),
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
        actions.contains(&Action::SyncRoles(MemberSync {
            server: Some(SERVER),
            member: role(7),
            add: Vec::new(),
            remove: [VERIFIED, MEMBER, OFFICER, PLAIN].map(role).to_vec(),
            nickname: None,
            roles_keeping_name: Vec::new(),
            in_run: false,
            reason: "Unlinked from Steve".into(),
        })),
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
    let actions = core.handle(super::player_links::mojang("Alex"), now);
    assert!(
        actions.contains(&Action::SyncRoles(MemberSync {
            server: Some(SERVER),
            member: role(8),
            add: vec![role(VERIFIED)],
            remove: Vec::new(),
            nickname: Some("Alex".into()),
            roles_keeping_name: Vec::new(),
            in_run: false,
            reason: "Linked to Alex in Minecraft".into(),
        })),
        "{actions:?}"
    );
}

#[test]
fn a_join_before_the_member_list_keeps_the_guild_member_roles_as_they_are() {
    let (mut core, now) = core_with_bot_access(synced_settings());
    let actions = core.handle(line("[VIP] Steve joined the guild!"), now);
    assert!(
        actions.contains(&sync(&[VERIFIED], &[], "Linked to Steve in Minecraft")),
        "{actions:?}"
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
        actions.contains(&Action::SyncRoles(MemberSync {
            server: Some(SERVER),
            member: role(7),
            add: Vec::new(),
            remove: [VERIFIED, MEMBER, OFFICER, PLAIN].map(role).to_vec(),
            nickname: None,
            roles_keeping_name: Vec::new(),
            in_run: false,
            reason: "Unlinked from Steve".into(),
        })),
        "{actions:?}"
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
            read_of(&[7]),
            sync(
                &[VERIFIED, MEMBER, EVENTS, OFFICER],
                &[PLAIN],
                "Steve is Officer in the guild"
            ),
            Action::SetAccountState(AccountState::Speaking),
            account_lookup(),
        ]
    );
    let actions = core.handle(line("[VIP] Steve left the guild!"), now);
    assert_eq!(
        actions[0],
        sync(
            &[VERIFIED],
            &[MEMBER, EVENTS, OFFICER, PLAIN],
            "Steve isn't in the guild"
        )
    );
}

// The read 6 hours after the first list goes out. The time returned is when Hypixel answers.
pub(super) fn second_read_sent(core: &mut Core, now: Instant) -> Instant {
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

pub(super) fn read_members(core: &mut Core, now: Instant) -> Vec<Action> {
    core.handle(Event::Tick, now);
    list_again(core, now)
}

pub(super) fn list_again(core: &mut Core, now: Instant) -> Vec<Action> {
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
            read_of(&[7]),
            sync(&[], &[], "Steve is Officer in the guild"),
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
        [in_run(sync(
            &[VERIFIED, MEMBER, OFFICER],
            &[PLAIN],
            "Steve is Officer in the guild"
        ))]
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
        [in_run(sync(
            &[MEMBER, OFFICER],
            &[PLAIN, VERIFIED],
            "Steve is Officer in the guild"
        ))]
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
