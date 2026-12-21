use super::auto_links::{directory_knows, link};
use super::*;

const STEVE_MEMBER: u64 = 7;
const ALEX_MEMBER: u64 = 8;
const EXEMPT: u64 = 38;
const OTHER: u64 = 50;

fn id(id: u64) -> NonZeroU64 {
    NonZeroU64::new(id).unwrap()
}

// The format of the captured /g members output, with Steve and Alex added as members.
const MEMBERS: [&str; 11] = [
    "-----------------------------------------------------",
    "Guild Name: Quiet Harbor Lanterns",
    "",
    "                             -- Guild Master --",
    "[VIP+] TIDEWATERRRRRRRR ●  ",
    "",
    "                             -- Member --",
    "[VIP] Steve ●  [VIP] Alex ●  ",
    "Total Members: 3",
    "Online Members: 2",
    "-----------------------------------------------------",
];

fn nickname_settings(exempt: &[u64]) -> (Settings, Kept) {
    (
        settings()
            .with_sync_nicknames(true)
            .with_nickname_exempt_roles(exempt.iter().map(|&role| id(role)).collect()),
        Kept {
            links: vec![link(STEVE_MEMBER, "Steve"), link(ALEX_MEMBER, "Alex")],
            player_names: directory_knows(&["Steve", "Alex"]),
            ..Kept::default()
        },
    )
}

// The role syncs and role reads of a read of the member list.
fn read_members(core: &mut Core, now: Instant) -> Vec<Action> {
    core.handle(Event::Tick, now);
    MEMBERS
        .iter()
        .flat_map(|text| core.handle(line(text), now))
        .filter(|action| {
            matches!(
                action,
                Action::SyncRoles { .. } | Action::ReadMemberRoles { .. }
            )
        })
        .collect()
}

fn name_of(member: u64) -> &'static str {
    if member == STEVE_MEMBER {
        "Steve"
    } else {
        "Alex"
    }
}

// The sync of a listed member, which the member list gives.
fn nickname(member: u64, nickname: Option<&str>) -> Action {
    Action::SyncRoles {
        channel: Some(GUILD_CHANNEL),
        member: id(member),
        add: Vec::new(),
        remove: Vec::new(),
        nickname: nickname.map(String::from),
        roles_out_of_reach: Vec::new(),
        in_run: false,
        reason: format!("{} is Member in the guild", name_of(member)),
    }
}

// A rename on its own, such as after a read of the member's roles.
fn renamed(member: u64) -> Action {
    let mut action = nickname(member, Some(name_of(member)));
    if let Action::SyncRoles { reason, .. } = &mut action {
        *reason = format!("Linked to {} in Minecraft", name_of(member));
    }
    action
}

fn read_roles(member: u64) -> Action {
    Action::ReadMemberRoles {
        channel: Some(GUILD_CHANNEL),
        member: id(member),
    }
}

fn has_roles(member: u64, roles: &[u64]) -> Event {
    Event::MemberRoles {
        member: id(member),
        roles: MemberRoles::Roles(roles.iter().map(|&role| id(role)).collect()),
    }
}

#[test]
fn without_exempt_roles_every_linked_member_gets_the_minecraft_name() {
    let (mut core, now) = core_with_bot_access(nickname_settings(&[]));
    assert_eq!(
        read_members(&mut core, now),
        [
            nickname(STEVE_MEMBER, Some("Steve")),
            nickname(ALEX_MEMBER, Some("Alex")),
        ]
    );
}

#[test]
fn a_member_with_an_exempt_role_keeps_their_nickname() {
    let (mut core, now) = core_with_bot_access(nickname_settings(&[EXEMPT]));
    assert_eq!(
        read_members(&mut core, now),
        [
            nickname(STEVE_MEMBER, None),
            read_roles(STEVE_MEMBER),
            nickname(ALEX_MEMBER, None),
            read_roles(ALEX_MEMBER),
        ]
    );
    let exempt = has_roles(STEVE_MEMBER, &[OTHER, EXEMPT]);
    assert_eq!(core.handle(exempt, now), []);
    assert_eq!(
        core.handle(has_roles(ALEX_MEMBER, &[OTHER]), now),
        [renamed(ALEX_MEMBER)]
    );
}

#[test]
fn a_failed_read_of_the_roles_sets_no_nickname() {
    let (mut core, now) = core_with_bot_access(nickname_settings(&[EXEMPT]));
    read_members(&mut core, now);
    let failed = Event::MemberRoles {
        member: id(STEVE_MEMBER),
        roles: MemberRoles::Failed,
    };
    assert_eq!(core.handle(failed, now), []);
    assert_eq!(
        core.handle(has_roles(STEVE_MEMBER, &[]), now),
        [renamed(STEVE_MEMBER)]
    );
}

#[test]
fn losing_the_exempt_role_sets_the_minecraft_name_at_the_next_sync() {
    let (mut core, now) = core_with_bot_access(nickname_settings(&[EXEMPT]));
    read_members(&mut core, now);
    assert_eq!(core.handle(has_roles(STEVE_MEMBER, &[EXEMPT]), now), []);
    let promoted = "[VIP] Steve was promoted from Member to Officer";
    let actions = core.handle(line(promoted), now);
    assert!(actions.contains(&read_roles(STEVE_MEMBER)), "{actions:?}");
    assert_eq!(
        core.handle(has_roles(STEVE_MEMBER, &[OTHER]), now),
        [renamed(STEVE_MEMBER)]
    );
}

#[test]
fn a_member_whom_discord_refused_to_rename_is_not_tried_again() {
    for exempt in [&[][..], &[EXEMPT][..]] {
        let (mut core, now) = core_with_bot_access(nickname_settings(exempt));
        read_members(&mut core, now);
        core.handle(has_roles(STEVE_MEMBER, &[]), now);
        assert_eq!(
            core.handle(Event::NicknameRefused(id(STEVE_MEMBER)), now),
            []
        );
        guild_info_sent(&mut core, now);
        let later = now + Duration::from_secs(6 * 3600);
        let alex = match exempt.is_empty() {
            true => vec![nickname(ALEX_MEMBER, Some("Alex"))],
            false => vec![nickname(ALEX_MEMBER, None), read_roles(ALEX_MEMBER)],
        };
        let mut expected = vec![nickname(STEVE_MEMBER, None)];
        expected.extend(alex);
        assert_eq!(read_members(&mut core, later), expected, "{exempt:?}");
        assert_eq!(core.handle(has_roles(STEVE_MEMBER, &[]), later), []);
    }
}

#[test]
fn exempt_roles_set_in_the_panel_apply_at_once() {
    let (mut core, now) = core_with_bot_access(nickname_settings(&[]));
    read_members(&mut core, now);
    super::panel::open(&mut core, now);
    let actions = core.handle(
        super::panel::panel_press("set:discord.nickname_exempt_roles", &["38"], "b1"),
        now,
    );
    assert!(actions.contains(&read_roles(STEVE_MEMBER)), "{actions:?}");
    assert_eq!(core.handle(has_roles(STEVE_MEMBER, &[EXEMPT]), now), []);
}

fn manage_nicknames(granted: bool) -> Event {
    bot_access(BotAccess {
        manage_roles: true,
        manage_nicknames: granted,
        ..BotAccess::default()
    })
}

#[test]
fn without_manage_nicknames_nobody_is_renamed_until_the_bot_gets_it() {
    let (mut core, now) = connected_core_with(nickname_settings(&[]));
    read_members(&mut core, now);
    core.handle(Event::NicknameRefused(id(STEVE_MEMBER)), now);
    // Discord refuses every rename without the permission, so the refusal says nothing.
    core.handle(Event::NicknameRefused(id(ALEX_MEMBER)), now);
    assert_eq!(
        core.handle(manage_nicknames(false), now),
        [Action::SetCommands {
            server: SERVER,
            shown: true
        }]
    );
    guild_info_sent(&mut core, now);
    let later = now + Duration::from_secs(6 * 3600);
    assert_eq!(
        read_members(&mut core, later),
        [nickname(STEVE_MEMBER, None), nickname(ALEX_MEMBER, None)]
    );
    let page = super::panel::text(super::panel::panel_of(&core.handle(
        super::panel::member_press("open:nicknames", &[], &[ADMIN_ROLE], false, "t1"),
        later,
    )));
    assert!(
        page.contains("> ⚠️ **Nickname sync is off** until the bot has Manage Nicknames."),
        "{page}"
    );
    let syncs = |actions: Vec<Action>| -> Vec<Action> {
        actions
            .into_iter()
            .filter(|action| matches!(action, Action::SyncRoles { .. }))
            .collect()
    };
    assert_eq!(
        syncs(core.handle(manage_nicknames(true), later)),
        [in_run(nickname(STEVE_MEMBER, Some("Steve")))]
    );
    let steve = Event::MemberSynced {
        member: id(STEVE_MEMBER),
        outcome: SyncOutcome::Done,
    };
    assert_eq!(
        syncs(core.handle(steve, later)),
        [in_run(nickname(ALEX_MEMBER, Some("Alex")))]
    );
}

const ABOVE_BOT: u64 = 40;

// Steve owns the server, and the bot's highest role is below ABOVE_BOT.
fn steve_owns_the_server(manage_nicknames: bool) -> Event {
    bot_access(BotAccess {
        manage_roles: true,
        manage_nicknames,
        owner: Some(id(STEVE_MEMBER)),
        top_role: 20,
        role_positions: [(id(OTHER), 5), (id(ABOVE_BOT), 30)].into(),
        ..BotAccess::default()
    })
}

// Discord refuses to rename the server owner and a member with a role above the bot's. The
// first sync after a start sends no rename to the owner, and the rename of the others goes only
// to a member without a role at or above the bot's, which the adapter sees in its read.
#[test]
fn the_owner_and_a_member_above_the_bot_get_no_rename() {
    let (mut core, now) = connected_core_with(nickname_settings(&[]));
    core.handle(steve_owns_the_server(true), now);
    assert_eq!(
        read_members(&mut core, now),
        [
            nickname(STEVE_MEMBER, None),
            keeping_name(nickname(ALEX_MEMBER, Some("Alex")), &[ABOVE_BOT]),
        ]
    );
}

// The Nicknames page lists the members whom the bot can't rename, so the summary leaves them out.
#[test]
fn a_sync_run_sends_no_rename_to_the_owner_or_a_member_above_the_bot() {
    let (mut core, now) = connected_core_with(nickname_settings(&[]));
    core.handle(steve_owns_the_server(false), now);
    read_members(&mut core, now);
    let run = core.handle(steve_owns_the_server(true), now);
    let syncs = |actions: Vec<Action>| -> Vec<Action> {
        (actions.into_iter())
            .filter(|action| {
                matches!(
                    action,
                    Action::SyncRoles { .. } | Action::ReadMemberRoles { .. }
                )
            })
            .collect()
    };
    assert_eq!(syncs(run), [in_run(nickname(STEVE_MEMBER, None))]);
    let steve = Event::MemberSynced {
        member: id(STEVE_MEMBER),
        outcome: SyncOutcome::Done,
    };
    assert_eq!(
        syncs(core.handle(steve, now)),
        [in_run(keeping_name(
            nickname(ALEX_MEMBER, Some("Alex")),
            &[ABOVE_BOT]
        ))]
    );
    let alex = Event::MemberSynced {
        member: id(ALEX_MEMBER),
        outcome: SyncOutcome::NameKept,
    };
    let ended = core.handle(alex, now);
    let entry = ended
        .iter()
        .find_map(|action| match action {
            Action::Audit { card, .. } => card.sections.first().cloned(),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{ended:?}"));
    // The entry's last line is its time.
    assert_eq!(
        entry.rsplit_once('\n').map(|(text, _)| text),
        Some("**Role sync**\nSynced the roles of 2 members.")
    );
    // Alex can lose the role that kept the name, so the next sync tries the rename again.
    guild_info_sent(&mut core, now);
    let later = now + Duration::from_secs(6 * 3600);
    let synced = read_members(&mut core, later);
    assert!(
        synced.contains(&keeping_name(
            nickname(ALEX_MEMBER, Some("Alex")),
            &[ABOVE_BOT]
        )),
        "{synced:?}"
    );
}

// Until Discord sends the bot's access, the bridge can't tell whom Discord refuses to rename, so
// the renames of the first sync wait for it.
#[test]
fn a_rename_waits_for_the_bot_access() {
    let (mut core, now) = connected_core_with(nickname_settings(&[]));
    assert_eq!(
        read_members(&mut core, now),
        [nickname(STEVE_MEMBER, None), nickname(ALEX_MEMBER, None)]
    );
    let known: Vec<Action> = (core.handle(steve_owns_the_server(true), now).into_iter())
        .filter(|action| {
            matches!(
                action,
                Action::SyncRoles { .. } | Action::ReadMemberRoles { .. }
            )
        })
        .collect();
    assert_eq!(known, [keeping_name(renamed(ALEX_MEMBER), &[ABOVE_BOT])]);
}

const BOT_ROLE: u64 = 20;
const BESIDE_BOT: u64 = 21;

// Discord refuses to rename a member whose highest role is at the bot's highest role's position
// too, so a role beside the bot's keeps a member's name.
#[test]
fn a_role_beside_the_bots_highest_role_keeps_the_name() {
    let (mut core, now) = connected_core_with(nickname_settings(&[]));
    core.handle(
        bot_access(BotAccess {
            manage_roles: true,
            manage_nicknames: true,
            top_role: 20,
            role_positions: [(id(OTHER), 5), (id(BOT_ROLE), 20), (id(BESIDE_BOT), 20)].into(),
            ..BotAccess::default()
        }),
        now,
    );
    assert_eq!(
        read_members(&mut core, now),
        [
            keeping_name(
                nickname(STEVE_MEMBER, Some("Steve")),
                &[BOT_ROLE, BESIDE_BOT]
            ),
            keeping_name(nickname(ALEX_MEMBER, Some("Alex")), &[BOT_ROLE, BESIDE_BOT]),
        ]
    );
}
