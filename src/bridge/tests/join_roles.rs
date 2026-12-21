use super::own_permissions::read_sent;
use super::roles::{
    EVENTS, JOIN, MEMBER, OFFICER, PLAIN, VERIFIED, account_lookup, bot_role_at, manage_roles,
    read_members, role, sync, synced_settings,
};
use super::*;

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

#[test]
fn join_roles_are_given_once_and_taken_when_the_member_leaves() {
    let (mut core, now) = core_with_bot_access(join_role_settings(Vec::new()));
    assert_eq!(
        read_members(&mut core, now),
        [
            sync(
                &[VERIFIED, MEMBER, OFFICER, EVENTS, JOIN],
                &[PLAIN],
                "Steve is Officer in the guild"
            ),
            given(&[EVENTS, JOIN]),
            Action::Save(Part::BeenInGuild(true)),
            Action::SetAccountState(AccountState::Speaking),
            read_sent(),
            account_lookup(),
        ]
    );
    // Steve took a join role off, which the bridge does not give back.
    let actions = core.handle(line("[VIP] Steve was demoted from Officer to Member"), now);
    assert_eq!(
        actions[0],
        sync(
            &[VERIFIED, MEMBER, PLAIN],
            &[OFFICER],
            "Steve is Member in the guild"
        )
    );
    let actions = core.handle(line("[VIP] Steve left the guild!"), now);
    assert_eq!(
        actions[..2],
        [
            sync(
                &[VERIFIED],
                &[MEMBER, OFFICER, PLAIN, EVENTS, JOIN],
                "Steve isn't in the guild"
            ),
            given(&[]),
        ]
    );
    let actions = core.handle(line("[VIP] Steve joined the guild!"), now);
    assert_eq!(
        actions[..2],
        [
            sync(
                &[VERIFIED, MEMBER, EVENTS, JOIN],
                &[OFFICER, PLAIN],
                "Steve is in the guild"
            ),
            given(&[EVENTS, JOIN]),
        ]
    );
}

#[test]
fn join_roles_given_before_a_restart_are_not_given_again() {
    let steve = STEVE;
    let (mut core, now) = core_with_bot_access(join_role_settings(vec![(steve, role(EVENTS))]));
    assert_eq!(
        read_members(&mut core, now),
        [
            sync(
                &[VERIFIED, MEMBER, OFFICER, JOIN],
                &[PLAIN],
                "Steve is Officer in the guild"
            ),
            given(&[EVENTS, JOIN]),
            Action::Save(Part::BeenInGuild(true)),
            Action::SetAccountState(AccountState::Speaking),
            read_sent(),
            account_lookup(),
        ]
    );
}

#[test]
fn a_join_role_above_the_bot_is_given_once_the_bot_moves_above_it() {
    let (mut core, now) = connected_core_with(join_role_settings(Vec::new()));
    let positions = [
        (VERIFIED, 1),
        (MEMBER, 2),
        (OFFICER, 3),
        (PLAIN, 4),
        (EVENTS, 5),
        (JOIN, 25),
    ];
    core.handle(bot_role_at(20, &positions), now);
    let actions = read_members(&mut core, now);
    assert!(
        actions.contains(&keeping_name(
            sync(
                &[VERIFIED, MEMBER, OFFICER, EVENTS],
                &[PLAIN],
                "Steve is Officer in the guild"
            ),
            &[JOIN]
        )),
        "{actions:?}"
    );
    assert!(actions.contains(&given(&[EVENTS])), "{actions:?}");
    let moved = core.handle(bot_role_at(40, &positions), now);
    assert!(
        moved.contains(&in_run(sync(
            &[VERIFIED, MEMBER, OFFICER, JOIN],
            &[PLAIN],
            "Steve is Officer in the guild"
        ))),
        "{moved:?}"
    );
    assert!(moved.contains(&given(&[EVENTS, JOIN])), "{moved:?}");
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
    let (mut core, now) = core_with_bot_access(join_role_settings(Vec::new()));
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
                roles_out_of_reach: Vec::new(),
                in_run: false,
                reason: "Unlinked from Steve".into(),
            },
            Action::SyncRoles {
                channel: Some(GUILD_CHANNEL),
                member: role(8),
                add: [VERIFIED, MEMBER, OFFICER, EVENTS, JOIN].map(role).to_vec(),
                remove: vec![role(PLAIN)],
                nickname: Some("Steve".into()),
                roles_out_of_reach: Vec::new(),
                in_run: false,
                reason: "Steve is Officer in the guild".into(),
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
            roles_out_of_reach: Vec::new(),
            in_run: false,
            reason: "Unlinked from Steve".into(),
        }),
        "{actions:?}"
    );
    assert!(actions.contains(&given(&[])), "{actions:?}");
}

#[test]
fn join_roles_set_in_the_panel_go_to_linked_members_in_the_guild() {
    let (mut core, now) = core_with_bot_access(synced_settings());
    read_members(&mut core, now);
    super::panel::open(&mut core, now);
    let actions = core.handle(
        super::panel::panel_press("set:discord.join_roles", &["36"], "b1"),
        now,
    );
    assert!(
        actions.contains(&in_run(sync(
            &[VERIFIED, MEMBER, OFFICER, JOIN],
            &[PLAIN],
            "Steve is Officer in the guild"
        ))),
        "{actions:?}"
    );
    assert!(actions.contains(&given(&[JOIN])), "{actions:?}");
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
            roles_out_of_reach: Vec::new(),
            in_run: false,
            reason: "Role sync no longer gives this role".into(),
        }]
    );
    assert!(actions.contains(&given(&[])), "{actions:?}");
}

// After a long stop, the player directory no longer trusts its answer for a member whom the
// bridge never saw online, so the first member list holds the name as pending until Mojang
// answers. Until then the member may be in the guild, and keeps their roles.
#[test]
fn a_linked_member_whose_name_waits_for_mojang_keeps_their_roles() {
    let (settings, kept) = join_role_settings(vec![(STEVE, role(EVENTS)), (STEVE, role(JOIN))]);
    let kept = Kept {
        player_names: vec![PlayerName {
            uuid: STEVE,
            name: "Steve".into(),
            at: unix_time(1_700_000_000 - 15 * 86_400),
        }],
        ..kept
    };
    let (mut core, now) = core_with_bot_access((settings, kept));
    let actions = read_members(&mut core, now);
    assert!(
        actions.contains(&Action::Fetch(Fetch::UuidsOfNames(vec![
            "steve".into(),
            "tidewaterrrrrrrr".into()
        ]))) && actions.contains(&sync(&[VERIFIED], &[], "Linked to Steve in Minecraft")),
        "{actions:?}"
    );
    let saved_join_roles = |actions: &[Action]| {
        actions
            .iter()
            .any(|action| matches!(action, Action::Save(Part::GivenJoinRoles(_))))
    };
    assert!(!saved_join_roles(&actions), "{actions:?}");
    let mojang = fetched(
        Fetch::UuidOfName("steve".into()),
        super::auto_links::MOJANG_STEVE,
    );
    let actions = core.handle(mojang, now);
    assert!(
        actions.contains(&sync(
            &[VERIFIED, MEMBER, OFFICER],
            &[PLAIN],
            "Steve is Officer in the guild"
        )),
        "{actions:?}"
    );
    assert!(!saved_join_roles(&actions), "{actions:?}");
}

// Steve left while the bridge was offline, and the list shows Bob, whose name waits for Mojang.
#[test]
fn a_linked_member_outside_the_list_loses_their_roles_once_no_name_is_pending() {
    let (mut core, now) = core_with_bob_listed();
    let mojang = fetched(
        Fetch::UuidOfName("bob".into()),
        r#"{"id":"b0bb0bb0bb0bb0bb0bb0bb0bb0bb0bb0","name":"Bob"}"#,
    );
    let actions = core.handle(mojang, now);
    assert!(
        actions.contains(&sync(
            &[VERIFIED],
            &[MEMBER, OFFICER, PLAIN, EVENTS, JOIN],
            "Steve isn't in the guild"
        )) && actions.contains(&given(&[])),
        "{actions:?}"
    );
}

// A failed lookup of Bob holds Steve's roles until a lookup answers. No player has the name
// Bob, so Bob is a member who renamed, and Steve is outside the guild.
#[test]
fn a_name_that_no_player_has_holds_no_roles() {
    let (mut core, now) = core_with_bob_listed();
    let failed = fetched_with_limit(Fetch::UuidOfName("bob".into()), 500, "", None);
    let actions = core.handle(failed, now);
    assert!(
        !actions
            .iter()
            .any(|action| matches!(action, Action::SyncRoles { .. })),
        "{actions:?}"
    );
    let (mut core, now) = core_with_bob_listed();
    let actions = core.handle(no_player("bob"), now);
    assert!(
        actions.contains(&sync(
            &[VERIFIED],
            &[MEMBER, OFFICER, PLAIN, EVENTS, JOIN],
            "Steve isn't in the guild"
        )),
        "{actions:?}"
    );
}

fn core_with_bob_listed() -> (Core, Instant) {
    let (mut core, now) = ready_core_with(join_role_settings(vec![
        (STEVE, role(EVENTS)),
        (STEVE, role(JOIN)),
    ]));
    core.handle(bot_has_role_sync_permissions(), now);
    core.handle(Event::Tick, now);
    let list = [
        "-----------------------------------------------------",
        "Guild Name: Quiet Harbor Lanterns",
        "",
        "                             -- Guild Master --",
        "[VIP+] TIDEWATERRRRRRRR ●  ",
        "",
        "                             -- Member --",
        "Bob ●  ",
        "Total Members: 2",
        "Online Members: 1",
        "-----------------------------------------------------",
    ];
    let actions: Vec<Action> = (list.iter())
        .flat_map(|text| core.handle(line(text), now))
        .collect();
    assert!(
        actions.contains(&Action::Fetch(Fetch::UuidOfName("bob".into())))
            && actions.contains(&sync(&[VERIFIED], &[], "Linked to Steve in Minecraft")),
        "{actions:?}"
    );
    (core, now)
}
