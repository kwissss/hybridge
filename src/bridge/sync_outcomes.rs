// What Discord did with the changes of a role sync.
use std::num::NonZeroU64;

#[derive(Debug, Clone, PartialEq)]
pub enum SyncOutcome {
    NotOnServer,
    // Each role of the action's `add` and `remove`, with what Discord did.
    Answered {
        given: Vec<(NonZeroU64, RoleResult)>,
        taken: Vec<(NonZeroU64, RoleResult)>,
        nickname: NicknameResult,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RoleResult {
    // Discord changed the role, or the member was already as the sync wants.
    Done,
    // Discord answered with a 403.
    Refused,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NicknameResult {
    // Also for a sync without a nickname.
    Done,
    // Discord refused the nickname, as it does for the server owner and for a member whose
    // highest role is above the bot's.
    Refused,
    // The member has a role in `roles_keeping_name`, so the sync left the nickname as it is.
    Kept,
    Failed,
}

impl SyncOutcome {
    // The answer to a sync that ended before Discord answered any of its changes.
    pub fn failed(add: &[NonZeroU64], remove: &[NonZeroU64], renames: bool) -> SyncOutcome {
        let failed = |roles: &[NonZeroU64]| {
            (roles.iter())
                .map(|&role| (role, RoleResult::Failed))
                .collect()
        };
        SyncOutcome::Answered {
            given: failed(add),
            taken: failed(remove),
            nickname: if renames {
                NicknameResult::Failed
            } else {
                NicknameResult::Done
            },
        }
    }
}
