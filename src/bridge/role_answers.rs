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
                let mut gone = sent.map(|sync| sync.remove).unwrap_or_default();
                gone.extend(self.waiting_removals.leaving_roles(member));
                (Vec::new(), gone)
            }
        };
        if self.join_roles_changed(member, &given, &taken) {
            actions.push(self.save_given_join_roles());
        }
        let queue = &self.role_queue;
        self.role_sync.giving.retain(|&(of, role)| {
            of != member || queue.pending(member, role) == Some(Pending::Give)
        });
        self.leaving_roles_answered(member, in_run, outcome, &taken);
        if self.waiting_removals.unsaved() {
            actions.push(self.save_waiting_removals());
        }
        if let SyncOutcome::Answered {
            nickname: NicknameResult::Refused,
            ..
        } = outcome
        {
            self.nickname_refused(member);
        }
        // The summary of the run names the refused roles.
        let in_summary = in_run && self.run_counts(member);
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

    fn leaving_roles_answered(
        &mut self,
        member: NonZeroU64,
        in_run: bool,
        outcome: &SyncOutcome,
        taken: &[NonZeroU64],
    ) {
        let SyncOutcome::Answered {
            given,
            taken: results,
            ..
        } = outcome
        else {
            (self.waiting_removals).forget_member_roles(|of, _| of == member);
            return;
        };
        // While a sync that gives the role again is on its way, the role still leaves after it.
        let gone: Vec<NonZeroU64> = (taken.iter().copied())
            .filter(|&role| !self.role_queue.gives(member, role))
            .collect();
        let kept: Vec<NonZeroU64> = (self.waiting_removals.leaving_roles(member))
            .filter(|&role| self.given_to_keep(member, role, given))
            .collect();
        (self.waiting_removals).forget_member_roles(|of, role| {
            of == member && (gone.contains(&role) || kept.contains(&role))
        });
        if in_run {
            self.keep_dropped_not_taken(member, taken);
        }
        for (role, result) in results {
            let failed = *result == RoleResult::Failed;
            (self.waiting_removals).removal_answered(member, *role, failed);
        }
    }

    // Whether this answer gave a leaving role that is a given join role now, and no later sync
    // takes it.
    fn given_to_keep(
        &self,
        member: NonZeroU64,
        role: NonZeroU64,
        given: &[(NonZeroU64, RoleResult)],
    ) -> bool {
        given.contains(&(role, RoleResult::Done))
            && self.role_queue.pending(member, role) != Some(Pending::Take)
            && (self.links.of_discord(member)).is_some_and(|link| {
                self.gives_as_join_role(link, role)
                    && self.role_sync.given.contains(&(link.uuid, role))
            })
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
            .filter(|&role| self.role_sync.giving.contains(&(member, role)))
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

fn roles_with<'a>(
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
