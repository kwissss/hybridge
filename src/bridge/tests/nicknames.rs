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

fn nickname(member: u64, nickname: Option<&str>) -> Action {
    Action::SyncRoles {
        channel: Some(GUILD_CHANNEL),
        member: id(member),
        add: Vec::new(),
        remove: Vec::new(),
        nickname: nickname.map(String::from),
        in_run: false,
    }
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
    let (mut core, now) = connected_core_with(nickname_settings(&[]));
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
    let (mut core, now) = connected_core_with(nickname_settings(&[EXEMPT]));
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
        [nickname(ALEX_MEMBER, Some("Alex"))]
    );
}

#[test]
fn a_failed_read_of_the_roles_sets_no_nickname() {
    let (mut core, now) = connected_core_with(nickname_settings(&[EXEMPT]));
    read_members(&mut core, now);
    let failed = Event::MemberRoles {
        member: id(STEVE_MEMBER),
        roles: MemberRoles::Failed,
    };
    assert_eq!(core.handle(failed, now), []);
    assert_eq!(
        core.handle(has_roles(STEVE_MEMBER, &[]), now),
        [nickname(STEVE_MEMBER, Some("Steve"))]
    );
}

#[test]
fn losing_the_exempt_role_sets_the_minecraft_name_at_the_next_sync() {
    let (mut core, now) = connected_core_with(nickname_settings(&[EXEMPT]));
    read_members(&mut core, now);
    assert_eq!(core.handle(has_roles(STEVE_MEMBER, &[EXEMPT]), now), []);
    let promoted = "[VIP] Steve was promoted from Member to Officer";
    let actions = core.handle(line(promoted), now);
    assert!(actions.contains(&read_roles(STEVE_MEMBER)), "{actions:?}");
    assert_eq!(
        core.handle(has_roles(STEVE_MEMBER, &[OTHER]), now),
        [nickname(STEVE_MEMBER, Some("Steve"))]
    );
}

#[test]
fn a_member_whom_discord_refused_to_rename_is_not_tried_again() {
    for exempt in [&[][..], &[EXEMPT][..]] {
        let (mut core, now) = connected_core_with(nickname_settings(exempt));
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
    let (mut core, now) = connected_core_with(nickname_settings(&[]));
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
    assert_eq!(core.handle(manage_nicknames(false), now), []);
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
