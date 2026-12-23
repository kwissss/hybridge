use std::num::NonZeroU64;

use super::{Action, Core, Part, PlayerUuid};

mod answers;
mod dropped_roles;
mod given_join_roles;
mod leaving_roles;
mod refusals;

// The leaving roles: the roles that the bridge must still take from members, kept until Discord
// confirms that they are gone, they are deleted, a link gives them again, or the member is not on
// the server.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WaitingRemovals {
    // The roles that the bridge no longer manages and that must leave every linked member, until
    // a sync run ends. A member who still has one then is in `members`.
    pub dropped: Vec<NonZeroU64>,
    // Each Discord member with the roles that leave them, and the player of the removed link, or
    // none for the roles that the bridge no longer manages and for the join roles of a linked
    // player who left the guild.
    pub members: Vec<(NonZeroU64, Vec<NonZeroU64>, Option<PlayerUuid>)>,
}

// What the bridge knows about the roles of members. A role change counts here once Discord
// confirms it. Only this module and its submodules change or save the records.
pub(super) struct RoleRecords {
    // The join roles that the bridge gave, by UUID, so that it never gives one twice. An unlink
    // forgets them. Such a role is always a given join role of the linked player, a leaving role
    // of the member, or both while it leaves a member who left the guild.
    given: Vec<(PlayerUuid, NonZeroU64)>,
    // The given join roles as the store has them.
    saved_given: Vec<(PlayerUuid, NonZeroU64)>,
    // The join roles that a sync on its way gives as such, by member and role. The verified role
    // of a player whom the bridge has not found in the guild is none, also when it is a join role.
    giving: Vec<(NonZeroU64, NonZeroU64)>,
    leaving: WaitingRemovals,
    // The leaving roles as the store has them. The join roles of a member who left the guild
    // become leaving roles without a save, because the given join roles stand for them until
    // Discord answers.
    saved_leaving: WaitingRemovals,
    // The dropped roles that the running sync run takes. Another one waits only in `leaving`, such
    // as one that an admin dropped during the run without Manage Roles, and the end of the run
    // does not clear it.
    run_dropped: Vec<NonZeroU64>,
    // The run passed over a member who keeps a dropped role, and that is not saved yet.
    passed_over: bool,
    // The leaving roles of members that failed, by member and role. They go again only with a
    // full sync.
    failed: Vec<(NonZeroU64, NonZeroU64)>,
    // The removals that this event made, which the role sync queue does not know yet.
    unqueued: Vec<(NonZeroU64, NonZeroU64)>,
    // The roles that Discord refused to give to a member or to take from them, by member and
    // role, until a change that can end the refusal, or a restart.
    refused: Vec<(NonZeroU64, NonZeroU64)>,
}

impl RoleRecords {
    pub(super) fn new(given: Vec<(PlayerUuid, NonZeroU64)>, leaving: WaitingRemovals) -> Self {
        Self {
            saved_given: given.clone(),
            given,
            giving: Vec::new(),
            saved_leaving: leaving.clone(),
            leaving,
            run_dropped: Vec::new(),
            passed_over: false,
            failed: Vec::new(),
            unqueued: Vec::new(),
            refused: Vec::new(),
        }
    }
}

impl Core {
    // The records belong to the bridge's old server.
    pub(super) fn forget_role_records(&mut self) -> Vec<Action> {
        let empty = RoleRecords::new(Vec::new(), WaitingRemovals::default());
        let before = std::mem::replace(&mut self.role_records, empty);
        let given = (!before.saved_given.is_empty()).then(|| Part::GivenJoinRoles(Vec::new()));
        let leaving = (before.saved_leaving != WaitingRemovals::default())
            .then(|| Part::WaitingRoleRemovals(WaitingRemovals::default()));
        (given.into_iter().chain(leaving))
            .map(Action::Save)
            .collect()
    }
}
