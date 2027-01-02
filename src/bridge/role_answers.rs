use std::num::NonZeroU64;

use super::cards::RED;
use super::log_entry::LogEntry;
use super::{Action, AlertKind, Core, Mark, NicknameResult, RoleResult, SyncOutcome};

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
        let (mut actions, not_taken) = self.roles_answered(member, outcome, in_summary);
        if let SyncOutcome::Answered {
            nickname: NicknameResult::Refused,
            ..
        } = outcome
        {
            self.nickname_refused(member);
        }
        if !not_taken.is_empty() && !in_summary {
            actions.push(role_not_taken(member, &not_taken));
        }
        if in_run {
            actions.extend(self.member_synced(member, outcome));
        }
        actions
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

    pub(super) fn not_on_server(&self) -> bool {
        matches!(self, Failure::NotOnServer)
    }

    // For another reason than a refusal.
    pub(super) fn failed_otherwise(&self) -> bool {
        matches!(self, Failure::Roles { failed: true, .. })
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
    let to_do = match roles.len() {
        1 => "Remove the role by hand.",
        _ => "Remove the roles by hand.",
    };
    let entry = LogEntry::new(Mark::Error, "Role not taken away", RED)
        .fact("Member", format!("<@{member}>"))
        .fact("Role", names.join(", "))
        .fact("What to do", to_do);
    Action::alert(AlertKind::RoleNotTaken, entry)
}
