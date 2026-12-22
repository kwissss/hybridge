use std::num::NonZeroU64;

use super::{Action, Core, NicknameResult, SyncOutcome};

// What a role sync changed counts here, once Discord answered it.
impl Core {
    pub(super) fn role_sync_answered(
        &mut self,
        member: NonZeroU64,
        in_run: bool,
        outcome: &SyncOutcome,
    ) -> Vec<Action> {
        if let SyncOutcome::Answered {
            nickname: NicknameResult::Refused,
            ..
        } = outcome
        {
            self.nickname_refused(member);
        }
        if in_run {
            return self.member_synced(member, outcome);
        }
        Vec::new()
    }
}
