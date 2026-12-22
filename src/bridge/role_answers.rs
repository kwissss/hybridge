use std::num::NonZeroU64;

use super::cards::{YELLOW, alert};
use super::role_queue::Pending;
use super::{Action, AlertKind, Core, NicknameResult, PlayerUuid, RoleResult, SyncOutcome};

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
        let (given, taken) = match outcome {
            SyncOutcome::Answered { given, taken, .. } => (
                roles_with(RoleResult::Done, given),
                roles_with(RoleResult::Done, taken),
            ),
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
        if self.leaving_roles_changed(member, in_run, outcome, &taken) {
            actions.push(self.save_waiting_removals());
        }
        if let SyncOutcome::Answered {
            nickname: NicknameResult::Refused,
            ..
        } = outcome
        {
            self.nickname_refused(member);
        }
        let not_taken = self.keep_role_refusals(member, outcome);
        if in_run {
            // The summary of the run names the refused roles.
            actions.extend(self.member_synced(member, outcome));
        } else if !not_taken.is_empty() {
            actions.push(role_not_taken(member, &not_taken));
        }
        actions
    }

    // The roles that Discord refused to take.
    fn keep_role_refusals(&mut self, member: NonZeroU64, outcome: &SyncOutcome) -> Vec<NonZeroU64> {
        let SyncOutcome::Answered { given, taken, .. } = outcome else {
            return Vec::new();
        };
        let not_given = roles_with(RoleResult::Refused, given);
        let not_taken = roles_with(RoleResult::Refused, taken);
        for role in not_given.into_iter().chain(not_taken.iter().copied()) {
            if !self.role_sync.refused_roles.contains(&(member, role)) {
                self.role_sync.refused_roles.push((member, role));
            }
        }
        not_taken
    }

    // Whether the leaving roles changed.
    fn leaving_roles_changed(
        &mut self,
        member: NonZeroU64,
        in_run: bool,
        outcome: &SyncOutcome,
        taken: &[NonZeroU64],
    ) -> bool {
        let SyncOutcome::Answered { taken: results, .. } = outcome else {
            return (self.waiting_removals).forget_member_roles(|of, _| of == member);
        };
        // While another removal of the role is on its way, its answer decides, because a sync
        // before it can give the role again.
        let gone: Vec<NonZeroU64> = (taken.iter().copied())
            .filter(|&role| self.role_queue.pending(member, role) != Some(Pending::Take))
            .collect();
        let forgot = (self.waiting_removals)
            .forget_member_roles(|of, role| of == member && gone.contains(&role));
        let kept = in_run && self.keep_dropped_not_taken(member, taken);
        for (role, result) in results {
            let failed = *result == RoleResult::Failed;
            (self.waiting_removals).removal_answered(member, *role, failed);
        }
        forgot || kept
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
        let given: Vec<NonZeroU64> = (given.iter().copied())
            .filter(|&role| self.join_role_ends(uuid, role))
            .collect();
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

pub(super) fn roles_with<'a>(
    wanted: RoleResult,
    results: impl IntoIterator<Item = &'a (NonZeroU64, RoleResult)>,
) -> Vec<NonZeroU64> {
    (results.into_iter())
        .filter(|(_, result)| *result == wanted)
        .map(|(role, _)| *role)
        .collect()
}

fn role_not_taken(member: NonZeroU64, roles: &[NonZeroU64]) -> Action {
    let names: Vec<String> = roles.iter().map(|role| format!("<@&{role}>")).collect();
    let them = if roles.len() == 1 { "it" } else { "them" };
    let text = format!(
        "Discord refused to take {} from <@{member}>. Remove {them} by hand.",
        names.join(", ")
    );
    Action::alert(AlertKind::RoleNotTaken, alert(text, YELLOW))
}
