use std::num::NonZeroU64;

use super::{Action, Core, Part, PlayerUuid};

mod leaving_roles;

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
    leaving: WaitingRemovals,
    // The leaving roles as the store has them. The join roles of a member who left the guild
    // become leaving roles without a save, because the given join roles stand for them until
    // Discord answers.
    saved_leaving: WaitingRemovals,
    // The leaving roles of members that failed, by member and role. They go again only with a
    // full sync.
    failed: Vec<(NonZeroU64, NonZeroU64)>,
    // The removals that this event made, which the role sync queue does not know yet.
    unqueued: Vec<(NonZeroU64, NonZeroU64)>,
}

impl RoleRecords {
    pub(super) fn new(leaving: WaitingRemovals) -> Self {
        Self {
            saved_leaving: leaving.clone(),
            leaving,
            failed: Vec::new(),
            unqueued: Vec::new(),
        }
    }
}

impl Core {
    // The records belong to the bridge's old server.
    pub(super) fn forget_role_records(&mut self) -> Vec<Action> {
        let empty = RoleRecords::new(WaitingRemovals::default());
        let before = std::mem::replace(&mut self.role_records, empty);
        (before.saved_leaving != WaitingRemovals::default())
            .then(|| Action::Save(Part::WaitingRoleRemovals(WaitingRemovals::default())))
            .into_iter()
            .collect()
    }
}
