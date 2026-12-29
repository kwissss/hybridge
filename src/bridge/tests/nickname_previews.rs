use std::collections::HashMap;

use super::accounts::forcelink;
use super::panel::{open, panel_of, panel_press, rows, text};
use super::panel_redraws::other;
use super::player_links::{directory_knows, link};
use super::role_queue::role_jobs;
use super::sync_runs::takes;
use super::*;

const EXEMPT: u64 = 38;
const ABOVE_BOT: u64 = 40;

fn id(id: u64) -> NonZeroU64 {
    NonZeroU64::new(id).unwrap()
}

// Steve has another nickname, Alex has his Minecraft name, Bob has an exempt role, Carl has a
// role above the bot's, Dave owns the server, and PolarBlunk left it.
fn six_links() -> (Settings, Kept) {
    let players = ["Steve", "Alex", "Bob", "Carl", "Dave", "PolarBlunk"];
    (
        settings().with_nickname_exempt_roles(vec![id(EXEMPT)]),
        Kept {
            links: (7..)
                .zip(players)
                .map(|(member, player)| link(member, player))
                .collect(),
            player_names: directory_knows(&players),
            ..Kept::default()
        },
    )
}

fn named(member: u64, name: &str, roles: &[u64]) -> NamedMember {
    NamedMember {
        member: id(member),
        name: name.into(),
        roles: roles.iter().map(|&role| id(role)).collect(),
    }
}

pub(super) fn read_answered() -> Event {
    Event::Nicknames {
        server: Some(SERVER),
        read: NicknameRead::Members(vec![
            named(7, "steve_the_builder", &[]),
            named(8, "Alex", &[]),
            named(9, "bobby", &[EXEMPT]),
            named(10, "carl", &[ABOVE_BOT]),
            named(11, "dave", &[]),
        ]),
    }
}

pub(super) fn nickname_core() -> (Core, Instant) {
    let (mut core, now) = connected_core_with(six_links());
    core.handle(
        bot_access(BotAccess {
            manage_roles: true,
            manage_nicknames: true,
            owner: Some(id(11)),
            top_role: 20,
            role_positions: HashMap::from([(id(EXEMPT), 5), (id(ABOVE_BOT), 30)]),
            ..BotAccess::default()
        }),
        now,
    );
    open(&mut core, now);
    core.handle(panel_press("area:nicknames", &[], "b0"), now);
    (core, now)
}

pub(super) fn turn_on(core: &mut Core, now: Instant) -> Vec<Action> {
    core.handle(panel_press("toggle:discord.sync_nicknames", &[], "b1"), now)
}

// The panel's edit after the read of the nicknames.
pub(super) fn edit_of(actions: &[Action]) -> &Panel {
    actions
        .iter()
        .find_map(|action| match action {
            Action::EditPanel { panel, .. } => Some(panel),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no edit: {actions:?}"))
}

fn saved(actions: &[Action]) -> bool {
    actions
        .iter()
        .any(|action| matches!(action, Action::SaveSetting(_)))
}

#[test]
fn turning_nickname_sync_on_reads_the_nicknames_first_and_saves_nothing() {
    let (mut core, now) = nickname_core();
    let actions = turn_on(&mut core, now);
    assert!(!saved(&actions), "{actions:?}");
    assert!(
        actions.contains(&Action::ReadNicknames {
            server: Some(SERVER),
            members: (7..=12).map(id).collect(),
        }),
        "{actions:?}"
    );
    let shown = text(panel_of(&actions));
    assert!(
        shown.contains("-# Reading the members' nicknames from Discord…"),
        "{shown}"
    );
}

#[test]
fn the_preview_lists_who_would_be_renamed_and_counts_who_is_left_out() {
    let (mut core, now) = nickname_core();
    turn_on(&mut core, now);
    let actions = core.handle(read_answered(), now);
    let panel = edit_of(&actions);
    assert_eq!(
        text(panel),
        "## Nicknames\n\
         **1 member would be renamed.** Check the list, then confirm.\n\
         steve\\_the\\_builder → Steve\n\
         -# 1 member is named right already.\n\
         -# 1 member has a role that keeps their nickname.\n\
         -# 2 members can't be renamed, because they own the server or have a role above the bot's.\n\
         -# 1 member isn't on the Discord server."
    );
    assert_eq!(rows(panel), [vec!["Rename 1 member"], vec!["Back"]]);
}

#[test]
fn rename_saves_the_setting_and_renames_one_member_at_a_time() {
    let (mut core, now) = nickname_core();
    turn_on(&mut core, now);
    core.handle(read_answered(), now);
    let actions = core.handle(panel_press("nicknames:rename", &[], "b2"), now);
    assert!(saved(&actions), "{actions:?}");
    let syncs: Vec<&Action> = actions
        .iter()
        .filter(|action| matches!(action, Action::SyncRoles { .. }))
        .collect();
    assert_eq!(
        syncs,
        [&Action::SyncRoles(MemberSync {
            server: Some(SERVER),
            member: id(7),
            add: Vec::new(),
            remove: Vec::new(),
            nickname: Some("Steve".into()),
            roles_keeping_name: vec![id(ABOVE_BOT)],
            in_run: true,
            reason: "Linked to Steve in Minecraft".into(),
        })]
    );
    let shown = text(panel_of(&actions));
    assert!(shown.contains("Renaming members… 0 of 1 done."), "{shown}");
    let done = core.handle(super::renamed(id(7), true, NicknameResult::Done), now);
    let entry = done
        .iter()
        .find_map(|action| match action {
            Action::Audit { card, .. } => card.sections.first().cloned(),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{done:?}"));
    assert!(
        entry.starts_with("**Nickname sync**\nRenamed 1 member.\n"),
        "{entry}"
    );
}

#[test]
fn without_manage_nicknames_rename_saves_the_setting_and_waits_for_the_permission() {
    let (mut core, now) = nickname_core();
    core.handle(
        bot_access(BotAccess {
            manage_roles: true,
            ..BotAccess::default()
        }),
        now,
    );
    turn_on(&mut core, now);
    core.handle(read_answered(), now);
    let actions = core.handle(panel_press("nicknames:rename", &[], "b2"), now);
    assert!(saved(&actions), "{actions:?}");
    assert!(
        !actions
            .iter()
            .any(|action| matches!(action, Action::SyncRoles { .. })),
        "{actions:?}"
    );
}

#[test]
fn back_leaves_nickname_sync_off() {
    let (mut core, now) = nickname_core();
    turn_on(&mut core, now);
    core.handle(read_answered(), now);
    let actions = core.handle(panel_press("nicknames:cancel", &[], "b2"), now);
    assert!(!saved(&actions));
    let shown = panel_of(&actions);
    assert!(!text(shown).contains("would be renamed"), "{}", text(shown));
    assert!(super::panel::labels(shown).contains(&"Off"), "{shown:?}");
}

#[test]
fn turning_nickname_sync_off_saves_at_once_and_renames_nobody() {
    let (mut core, now) =
        connected_core_with((six_links().0.with_sync_nicknames(true), six_links().1));
    open(&mut core, now);
    let actions = turn_on(&mut core, now);
    assert!(saved(&actions));
    assert!(
        !actions.iter().any(|action| matches!(
            action,
            Action::SyncRoles { .. } | Action::ReadNicknames { .. }
        )),
        "{actions:?}"
    );
}

#[test]
fn the_preview_shows_20_members_on_each_page() {
    let players: Vec<String> = (0..25).map(|index| format!("Player{index:02}")).collect();
    let names: Vec<&str> = players.iter().map(String::as_str).collect();
    let (mut core, now) = core_with_bot_access(Kept {
        links: (100..)
            .zip(&names)
            .map(|(member, player)| link(member, player))
            .collect(),
        player_names: directory_knows(&names),
        ..Kept::default()
    });
    open(&mut core, now);
    core.handle(panel_press("area:nicknames", &[], "b0"), now);
    turn_on(&mut core, now);
    let members = (100..125).map(|member| named(member, "old", &[])).collect();
    let first = text(edit_of(&core.handle(
        Event::Nicknames {
            server: Some(SERVER),
            read: NicknameRead::Members(members),
        },
        now,
    )));
    assert_eq!(first.matches("old → ").count(), 20, "{first}");
    assert!(first.contains("-# Page 1 of 2"), "{first}");
    let second = text(panel_of(
        &core.handle(panel_press("nicknames:next", &[], "b3"), now),
    ));
    assert_eq!(second.matches("old → ").count(), 5, "{second}");
    assert!(second.contains("old → Player24"), "{second}");
}

#[test]
fn a_failed_read_says_so_and_offers_no_rename() {
    let (mut core, now) = nickname_core();
    turn_on(&mut core, now);
    let actions = core.handle(
        Event::Nicknames {
            server: Some(SERVER),
            read: NicknameRead::Failed,
        },
        now,
    );
    let shown = edit_of(&actions);
    assert!(
        text(shown).contains("Discord didn't send the members' nicknames. Go back and try again."),
        "{}",
        text(shown)
    );
    assert_eq!(rows(shown), [vec!["Back"]]);
}

// Each panel keeps its own preview, so a second admin who opens the page leaves the first
// admin's preview as it is.
#[test]
fn a_second_panel_on_the_page_keeps_the_first_panels_preview() {
    let (mut core, now) = nickname_core();
    turn_on(&mut core, now);
    core.handle(read_answered(), now);
    core.handle(other("open:overview", "c1"), now);
    let opened = core.handle(other("area:nicknames", "c2"), now);
    assert!(
        !text(panel_of(&opened)).contains("would be renamed"),
        "{}",
        text(panel_of(&opened))
    );
    let actions = core.handle(panel_press("nicknames:rename", &[], "b2"), now);
    assert!(saved(&actions), "{actions:?}");
}

// Two admins look at the preview, and the first one's Confirm starts the renames.
#[test]
fn a_rename_during_a_sync_run_is_refused_until_the_run_ends() {
    let (mut core, now) = nickname_core();
    turn_on(&mut core, now);
    core.handle(other("open:overview", "c1"), now);
    core.handle(other("area:nicknames", "c2"), now);
    core.handle(other("toggle:discord.sync_nicknames", "c3"), now);
    core.handle(read_answered(), now);
    core.handle(panel_press("nicknames:rename", &[], "b2"), now);
    let refused = core.handle(other("nicknames:rename", "c4"), now);
    assert!(
        format!("{refused:?}")
            .contains("A sync run is going. Stop it or wait until it ends, then try again."),
        "{refused:?}"
    );
}

// Discord refuses each rename without the permission.
#[test]
fn a_rename_of_many_members_ends_when_the_bot_loses_manage_nicknames() {
    let (mut core, now) = nickname_core();
    turn_on(&mut core, now);
    let read = NicknameRead::Members(vec![
        named(7, "steve_the_builder", &[]),
        named(8, "alex_the_miner", &[]),
    ]);
    core.handle(
        Event::Nicknames {
            server: Some(SERVER),
            read,
        },
        now,
    );
    let renamed = |actions: &[Action]| -> Vec<u64> {
        (actions.iter())
            .filter_map(|action| match action {
                Action::SyncRoles(MemberSync {
                    member, nickname, ..
                }) => nickname.is_some().then_some(member.get()),
                _ => None,
            })
            .collect()
    };
    let started = core.handle(panel_press("nicknames:rename", &[], "b2"), now);
    assert_eq!(renamed(&started), [8]);
    let without = bot_access(BotAccess {
        manage_roles: true,
        ..BotAccess::default()
    });
    core.handle(without, now);
    let alex = super::renamed(id(8), true, NicknameResult::Done);
    assert_eq!(renamed(&core.handle(alex, now)), Vec::<u64>::new());
}

// Discord adds a role above the bot's to a member after the preview read their roles.
#[test]
fn a_member_who_keeps_their_nickname_leaves_the_total_of_the_renames() {
    let (mut core, now) = nickname_core();
    turn_on(&mut core, now);
    let read = NicknameRead::Members(vec![
        named(7, "steve_the_builder", &[]),
        named(8, "alex_the_miner", &[]),
    ]);
    core.handle(
        Event::Nicknames {
            server: Some(SERVER),
            read,
        },
        now,
    );
    core.handle(panel_press("nicknames:rename", &[], "b2"), now);
    let kept = super::renamed(id(8), true, NicknameResult::Kept);
    let actions = core.handle(kept, now + Duration::from_secs(3));
    let shown = text(edit_of(&actions));
    assert!(shown.contains("Renaming members… 0 of 1 done."), "{shown}");
}

// The role was dropped while nobody was linked, so no sync run took it yet. The rename starts a
// role sync that takes it, and replaces that run at once.
#[test]
fn a_role_that_a_rename_run_does_not_take_still_leaves_at_the_next_sync() {
    const DROPPED: u64 = 31;
    let dropped = WaitingRemovals {
        dropped: vec![id(DROPPED)],
        members: Vec::new(),
    };
    let (settings, kept) = six_links();
    let kept = Kept {
        links: Vec::new(),
        waiting_role_removals: dropped,
        ..kept
    };
    let (mut core, now) = connected_core_with((settings, kept));
    core.handle(
        bot_access(BotAccess {
            manage_roles: true,
            manage_nicknames: true,
            top_role: 20,
            role_positions: HashMap::from([(id(DROPPED), 5)]),
            ..BotAccess::default()
        }),
        now,
    );
    core.handle(forcelink(3, &[ADMIN_ROLE], "7", "Steve"), now);
    core.handle(forcelink(3, &[ADMIN_ROLE], "8", "Alex"), now);
    open(&mut core, now);
    core.handle(panel_press("area:nicknames", &[], "b0"), now);
    turn_on(&mut core, now);
    let read = NicknameRead::Members(vec![
        named(7, "steve_the_builder", &[]),
        named(8, "alex_the_miner", &[]),
    ]);
    core.handle(
        Event::Nicknames {
            server: Some(SERVER),
            read,
        },
        now,
    );
    let started = role_jobs(core.handle(panel_press("nicknames:rename", &[], "b2"), now));
    assert_eq!(takes(&started, DROPPED), [7]);
    for (answered, renamed) in [(7, 8), (8, 7)] {
        let done = super::renamed(id(answered), true, NicknameResult::Done);
        let next = role_jobs(core.handle(done, now));
        assert!(
            matches!(&next[..], [Action::SyncRoles(sync)] if sync.member.get() == renamed),
            "{next:?}"
        );
        assert_eq!(takes(&next, DROPPED), [0; 0]);
    }
    core.handle(super::renamed(id(7), true, NicknameResult::Done), now);
    let listed = role_jobs(super::roles::read_members(&mut core, now));
    assert_eq!(takes(&listed, DROPPED), [7, 8]);
}
