use std::num::NonZeroU64;

use super::{Action, Core, NicknameResult, PlayerUuid, RoleResult, SyncOutcome};

// What a role sync changed counts here, once Discord answered it.
impl Core {
    pub(super) fn role_sync_answered(
        &mut self,
        member: NonZeroU64,
        in_run: bool,
        outcome: &SyncOutcome,
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        let sent = self.role_queue.answered(member);
        let done = |results: &[(NonZeroU64, RoleResult)]| -> Vec<NonZeroU64> {
            (results.iter())
                .filter(|(_, result)| *result == RoleResult::Done)
                .map(|(role, _)| *role)
                .collect()
        };
        let (given, taken) = match outcome {
            SyncOutcome::Answered { given, taken, .. } => (done(given), done(taken)),
            // The member's roles went with them. A join role that the sync gave or left alone
            // still counts as given, so it does not come again when the member comes back.
            SyncOutcome::NotOnServer => {
                let removed = sent.map(|sync| sync.remove);
                (Vec::new(), removed.unwrap_or_default())
            }
        };
        if self.join_roles_changed(member, &given, &taken) {
            actions.push(self.save_given_join_roles());
        }
        if let SyncOutcome::Answered {
            nickname: NicknameResult::Refused,
            ..
        } = outcome
        {
            self.nickname_refused(member);
        }
        if in_run {
            actions.extend(self.member_synced(member, outcome));
        }
        actions
    }

    // Whether the given join roles changed.
    fn join_roles_changed(
        &mut self,
        member: NonZeroU64,
        given: &[NonZeroU64],
        taken: &[NonZeroU64],
    ) -> bool {
        let Some(uuid) = self.links.of_discord(member).map(|link| link.uuid) else {
            return false;
        };
        let records = &mut self.role_sync.given;
        let before = records.len();
        records.retain(|(owner, role)| *owner != uuid || !taken.contains(role));
        let forgot = records.len() != before;
        let new: Vec<(PlayerUuid, NonZeroU64)> = (self.settings.join_roles().iter())
            .filter(|role| given.contains(role))
            .map(|&role| (uuid, role))
            .filter(|record| !records.contains(record))
            .collect();
        let gave = !new.is_empty();
        records.extend(new);
        forgot || gave
    }
}
