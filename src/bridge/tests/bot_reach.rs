use super::accounts::unlink_slash;
use super::panel::{open, text};
use super::roles::{
    MEMBER, OFFICER, PLAIN, VERIFIED, bot_role_at, manage_roles, read_members, role, sync,
    synced_settings,
};
use super::*;

// The bot's highest role at 20 is below the officer and member rank roles.
const POSITIONS: [(u64, i64); 4] = [(VERIFIED, 5), (MEMBER, 6), (OFFICER, 25), (PLAIN, 30)];

fn role_syncs(actions: Vec<Action>) -> Vec<Action> {
    actions
        .into_iter()
        .filter(|action| matches!(action, Action::SyncRoles { .. }))
        .collect()
}

fn steve_loses(roles: &[u64], reason: &str) -> Action {
    Action::SyncRoles(MemberSync {
        server: Some(SERVER),
        member: role(7),
        add: Vec::new(),
        remove: roles.iter().map(|&id| role(id)).collect(),
        nickname: None,
        roles_keeping_name: Vec::new(),
        in_run: false,
        reason: reason.into(),
    })
}

// Discord refuses a role at or above the bot's highest role.
#[test]
fn unlink_takes_no_role_above_the_bot() {
    let (mut core, now) = connected_core_with(synced_settings());
    core.handle(bot_role_at(20, &POSITIONS), now);
    assert_eq!(
        role_syncs(core.handle(unlink_slash(7, "", &[]), now)),
        [steve_loses(&[VERIFIED, MEMBER], "Unlinked from Steve")]
    );
}

// A removal that waited for Manage Roles keeps the roles above the bot's waiting until its role
// moves above them.
#[test]
fn a_waiting_removal_above_the_bot_stays_until_the_bot_moves_above_it() {
    let (mut core, now) = connected_core_with(synced_settings());
    core.handle(manage_roles(false), now);
    core.handle(unlink_slash(7, "", &[]), now);
    let granted = role_syncs(core.handle(bot_role_at(20, &POSITIONS), now));
    assert_eq!(
        granted,
        [steve_loses(&[VERIFIED, MEMBER], "Unlinked from Steve")]
    );
    assert_eq!(
        core.handle(confirmed(&granted[0]), now),
        [Action::Save(Part::WaitingRoleRemovals(WaitingRemovals {
            dropped: Vec::new(),
            members: vec![(role(7), vec![role(OFFICER), role(PLAIN)], Some(STEVE))],
        }))]
    );
    let moved = role_syncs(core.handle(bot_role_at(40, &POSITIONS), now));
    assert_eq!(
        moved,
        [steve_loses(&[OFFICER, PLAIN], "Unlinked from Steve")]
    );
    assert_eq!(
        core.handle(confirmed(&moved[0]), now),
        [Action::Save(Part::WaitingRoleRemovals(
            WaitingRemovals::default()
        ))]
    );
}

// Discord drops a deleted role from the server's roles, so the panel asks for another one, and
// role sync neither gives nor takes it.
#[test]
fn a_deleted_synced_role_shows_on_the_panel_and_leaves_role_sync() {
    let (mut core, now) = connected_core_with(synced_settings());
    let without_member = [(VERIFIED, 5), (OFFICER, 25), (PLAIN, 30)];
    core.handle(bot_role_at(40, &without_member), now);
    let shown = text(&open(&mut core, now));
    assert!(
        shown.contains("↳ ⚠️ **A guild member role was deleted.** Pick a new one under Role sync."),
        "{shown}"
    );
    assert!(!shown.contains("Move the bot's role"), "{shown}");
    let synced = read_members(&mut core, now);
    assert!(
        synced.contains(&sync(
            &[VERIFIED, OFFICER],
            &[PLAIN],
            "Steve is Officer in the guild"
        )),
        "{synced:?}"
    );
    assert_eq!(
        role_syncs(core.handle(unlink_slash(7, "", &[]), now)),
        [steve_loses(
            &[VERIFIED, OFFICER, PLAIN],
            "Unlinked from Steve"
        )]
    );
}

// A deleted role needs no removal, so it does not wait for the bot's role to move.
#[test]
fn a_waiting_removal_forgets_a_deleted_role() {
    let (mut core, now) = connected_core_with(synced_settings());
    core.handle(manage_roles(false), now);
    core.handle(unlink_slash(7, "", &[]), now);
    let without_member = [(VERIFIED, 5), (OFFICER, 25), (PLAIN, 30)];
    let granted = core.handle(bot_role_at(40, &without_member), now);
    let left = [VERIFIED, OFFICER, PLAIN].map(role).to_vec();
    assert!(
        granted.contains(&Action::Save(Part::WaitingRoleRemovals(WaitingRemovals {
            dropped: Vec::new(),
            members: vec![(role(7), left, Some(STEVE))],
        }))),
        "{granted:?}"
    );
    assert_eq!(
        role_syncs(granted),
        [steve_loses(
            &[VERIFIED, OFFICER, PLAIN],
            "Unlinked from Steve"
        )]
    );
}

#[test]
fn a_role_above_the_bot_waits_until_the_bot_moves_above_it() {
    let (mut core, now) = connected_core_with(synced_settings());
    core.handle(bot_role_at(20, &POSITIONS), now);
    let actions = without_sends(without_saves(read_members(&mut core, now)));
    assert!(
        actions.contains(&keeping_name(
            sync(&[VERIFIED, MEMBER], &[], "Steve is Officer in the guild"),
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
        [in_run(sync(
            &[VERIFIED, MEMBER, OFFICER],
            &[PLAIN],
            "Steve is Officer in the guild"
        ))]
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
            sync(
                &[MEMBER, OFFICER],
                &[PLAIN],
                "Steve is Officer in the guild"
            ),
            &[VERIFIED]
        ))]
    );
}
