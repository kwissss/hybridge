use std::num::NonZeroU64;

use super::cards::{YELLOW, alert};
use super::{Action, AlertKind, Core, NicknameResult, RoleResult, SyncOutcome};

// What follows from the answer to a role sync. The records of the roles are in `role_records.rs`.
impl Core {
    pub(super) fn role_sync_answered(
        &mut self,
        member: NonZeroU64,
        in_run: bool,
        outcome: &SyncOutcome,
    ) -> Vec<Action> {
        // The summary of the run names the refused roles.
        let in_summary = in_run && self.run_counts(member);
        let mut actions = self.roles_answered(member, outcome, in_summary);
        if let SyncOutcome::Answered {
            nickname: NicknameResult::Refused,
            ..
        } = outcome
        {
            self.nickname_refused(member);
        }
        let not_taken = self.keep_role_refusals(member, outcome, in_summary);
        if !not_taken.is_empty() && !in_summary {
            actions.push(role_not_taken(member, &not_taken));
        }
        if in_run {
            actions.extend(self.member_synced(member, outcome));
        }
        actions
    }

    // The roles that Discord refused to take. One that the member should have again needs no hand,
    // so it is none of them, and a later removal asks Discord again. In a run, the summary decides
    // that at its end.
    fn keep_role_refusals(
        &mut self,
        member: NonZeroU64,
        outcome: &SyncOutcome,
        in_summary: bool,
    ) -> Vec<NonZeroU64> {
        let SyncOutcome::Answered { given, taken, .. } = outcome else {
            return Vec::new();
        };
        let not_given = roles_with(RoleResult::Refused, given);
        let mut not_taken = roles_with(RoleResult::Refused, taken);
        not_taken.retain(|&role| in_summary || !self.should_have(member, role));
        for role in not_given.into_iter().chain(not_taken.iter().copied()) {
            if !self.role_sync.refused_roles.contains(&(member, role)) {
                self.role_sync.refused_roles.push((member, role));
            }
        }
        not_taken
    }

    pub(super) fn should_have(&self, member: NonZeroU64, role: NonZeroU64) -> bool {
        (self.links.of_discord(member))
            .is_some_and(|link| self.link_gives(link, role) == Some(true))
    }
}

// Why a sync run did not sync a member as it should.
pub(super) enum Failure {
    NotOnServer,
    Roles {
        not_given: Vec<NonZeroU64>,
        not_taken: Vec<NonZeroU64>,
        // Something failed for another reason than a refusal.
        failed: bool,
    },
}

impl Failure {
    // A refused nickname is no failure: the Nicknames page lists the members whom Discord
    // refuses to rename.
    pub(super) fn of(outcome: &SyncOutcome) -> Option<Failure> {
        let SyncOutcome::Answered {
            given,
            taken,
            nickname,
        } = outcome
        else {
            return Some(Failure::NotOnServer);
        };
        let not_given = roles_with(RoleResult::Refused, given);
        let not_taken = roles_with(RoleResult::Refused, taken);
        let failed = !roles_with(RoleResult::Failed, given.iter().chain(taken)).is_empty()
            || *nickname == NicknameResult::Failed;
        let failure = Failure::Roles {
            not_given,
            not_taken,
            failed,
        };
        (failed || failure.refused().next().is_some()).then_some(failure)
    }

    pub(super) fn refused(&self) -> impl Iterator<Item = &NonZeroU64> {
        let (not_given, not_taken): (&[_], &[_]) = match self {
            Failure::NotOnServer => (&[], &[]),
            Failure::Roles {
                not_given,
                not_taken,
                ..
            } => (not_given, not_taken),
        };
        not_given.iter().chain(not_taken)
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
