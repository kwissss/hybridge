use std::num::NonZeroU64;

use super::sync_reasons;

// The role sync of one member: gives them the roles in `add`, takes the roles in `remove`, and
// sets the nickname, unless the member has a role in `roles_keeping_name` after the role changes.
// Those are the roles at or above the bot's highest role, whose holders Discord refuses to
// rename, and the nickname exempt roles. Discord's audit log shows `reason` beside each change.
#[derive(Debug, Clone, PartialEq)]
pub struct MemberSync {
    pub server: Option<NonZeroU64>,
    pub member: NonZeroU64,
    pub add: Vec<NonZeroU64>,
    pub remove: Vec<NonZeroU64>,
    pub nickname: Option<String>,
    pub roles_keeping_name: Vec<NonZeroU64>,
    pub in_run: bool,
    pub reason: String,
}

// What a sync without an answer does to a role.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Pending {
    Give,
    Take,
}

impl MemberSync {
    // The later sync's roles win, as if both ran one after the other, and both reasons stay.
    pub(super) fn join(&mut self, later: MemberSync) {
        self.add.retain(|role| !later.remove.contains(role));
        self.remove.retain(|role| !later.add.contains(role));
        for (roles, earlier) in [(later.add, &mut self.add), (later.remove, &mut self.remove)] {
            for role in roles {
                if !earlier.contains(&role) {
                    earlier.push(role);
                }
            }
        }
        if later.nickname.is_some() {
            self.nickname = later.nickname;
            self.roles_keeping_name = later.roles_keeping_name;
        }
        self.in_run |= later.in_run;
        sync_reasons::join(&mut self.reason, later.reason);
    }

    pub fn changes_anything(&self) -> bool {
        !self.add.is_empty() || !self.remove.is_empty() || self.nickname.is_some()
    }

    pub(super) fn pending(&self, role: NonZeroU64) -> Option<Pending> {
        if self.add.contains(&role) {
            Some(Pending::Give)
        } else {
            self.remove.contains(&role).then_some(Pending::Take)
        }
    }
}
