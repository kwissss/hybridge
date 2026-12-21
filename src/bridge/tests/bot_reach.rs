use super::accounts::unlink_slash;
use super::roles::{
    MEMBER, OFFICER, PLAIN, VERIFIED, bot_role_at, manage_roles, role, synced_settings,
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

fn steve_loses(roles: &[u64]) -> Action {
    Action::SyncRoles {
        channel: Some(GUILD_CHANNEL),
        member: role(7),
        add: Vec::new(),
        remove: roles.iter().map(|&id| role(id)).collect(),
        nickname: None,
        in_run: false,
    }
}

// Discord refuses a role at or above the bot's highest role.
#[test]
fn unlink_takes_no_role_above_the_bot() {
    let (mut core, now) = connected_core_with(synced_settings());
    core.handle(bot_role_at(20, &POSITIONS), now);
    assert_eq!(
        role_syncs(core.handle(unlink_slash(7, "", &[]), now)),
        [steve_loses(&[VERIFIED, MEMBER])]
    );
}

// A removal that waited for Manage Roles keeps the roles above the bot's waiting until its role
// moves above them.
#[test]
fn a_waiting_removal_above_the_bot_stays_until_the_bot_moves_above_it() {
    let (mut core, now) = connected_core_with(synced_settings());
    core.handle(manage_roles(false), now);
    core.handle(unlink_slash(7, "", &[]), now);
    let granted = core.handle(bot_role_at(20, &POSITIONS), now);
    assert!(
        granted.contains(&Action::Save(Part::WaitingRoleRemovals(WaitingRemovals {
            dropped: Vec::new(),
            members: vec![(role(7), vec![role(OFFICER), role(PLAIN)])],
        }))),
        "{granted:?}"
    );
    assert_eq!(role_syncs(granted), [steve_loses(&[VERIFIED, MEMBER])]);
    let moved = core.handle(bot_role_at(40, &POSITIONS), now);
    assert!(
        moved.contains(&Action::Save(Part::WaitingRoleRemovals(
            WaitingRemovals::default()
        ))),
        "{moved:?}"
    );
    assert_eq!(role_syncs(moved), [steve_loses(&[OFFICER, PLAIN])]);
}
