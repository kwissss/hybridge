use super::*;

const VERIFIED: u64 = 31;
const MEMBER: u64 = 32;
const OFFICER: u64 = 33;
const PLAIN: u64 = 34;
const EVENTS: u64 = 35;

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

// The member list goes out after login, and its answer syncs the linked members.
fn core_with_roster() -> (Core, Instant) {
    let (mut core, now) = connected_core_with(synced_settings());
    let sent = sends(core.handle(Event::Tick, now));
    assert_eq!(sent, [Action::SendInGame("g members".into())]);
    let actions: Vec<Action> = MEMBERS
        .iter()
        .flat_map(|text| core.handle(line(text), now))
        .collect();
    assert_eq!(actions, [sync(&[VERIFIED, MEMBER, OFFICER], &[PLAIN])]);
    (core, now)
}

#[test]
fn the_member_list_sets_member_and_rank_roles() {
    core_with_roster();
}

#[test]
fn rank_changes_and_leaves_update_the_roles() {
    let (mut core, now) = core_with_roster();
    assert_eq!(
        core.handle(line("[VIP] Steve was demoted from Officer to Member"), now),
        [
            sync(&[VERIFIED, MEMBER, PLAIN], &[OFFICER]),
            embeds_to(
                GUILD_CHANNEL,
                vec![notification(
                    "[VIP] Steve was demoted from Officer to Member",
                    "Steve",
                    RED
                )]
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
            response: Response::Embed { embed, .. },
            ..
        },
    ] = reply.as_slice()
    else {
        panic!("{reply:?}");
    };
    let start = embed.description.find("!link ").unwrap() + 6;
    let code = &embed.description[start..start + 6];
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
    let (mut core, now) = core_with_roster();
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
    let (mut core, now) = core_with_roster();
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
    let (mut core, now) = core_with_roster();
    let mut link = slash("link", 8, "t2");
    if let Event::SlashCommand(slash) = &mut link {
        slash.arguments = vec![String::new()];
    }
    let reply = without_sends(core.handle(link, now));
    let [
        Action::Respond {
            response: Response::Embed { embed, .. },
            ..
        },
    ] = reply.as_slice()
    else {
        panic!("{reply:?}");
    };
    let start = embed.description.find("!link ").unwrap() + 6;
    let code = embed.description[start..start + 6].to_string();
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
    let (mut core, now) = core_with_roster();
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
        [sync(&[VERIFIED, MEMBER, EVENTS, OFFICER], &[PLAIN])]
    );
    let actions = core.handle(line("[VIP] Steve left the guild!"), now);
    assert_eq!(
        actions[0],
        sync(&[VERIFIED], &[MEMBER, EVENTS, OFFICER, PLAIN])
    );
}
