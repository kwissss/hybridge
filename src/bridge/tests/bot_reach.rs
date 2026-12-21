use super::accounts::unlink_slash;
use super::roles::{MEMBER, OFFICER, PLAIN, VERIFIED, bot_role_at, role, synced_settings};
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
