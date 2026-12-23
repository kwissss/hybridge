use std::num::NonZeroU64;

use crate::bridge::role_answers::roles_with;
use crate::bridge::role_queue::Pending;
use crate::bridge::{Action, Core, PlayerUuid, RoleResult, SyncOutcome};

// What a role sync changed counts here, once Discord answered it.
impl Core {
    // The saves, and the roles that Discord refused to take. `in_summary` tells whether the
    // running sync run counts this answer.
    pub(in crate::bridge) fn roles_answered(
        &mut self,
        member: NonZeroU64,
        outcome: &SyncOutcome,
        in_summary: bool,
    ) -> (Vec<Action>, Vec<NonZeroU64>) {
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
                gone.extend(self.role_records.leaving_roles(member));
                (Vec::new(), gone)
            }
        };
        self.join_roles_answered(member, &given, &taken);
        actions.extend(self.save_given_join_roles());
        let queue = &self.role_queue;
        self.role_records.giving.retain(|&(of, role)| {
            of != member || queue.pending(member, role) == Some(Pending::Give)
        });
        self.leaving_roles_answered(member, in_summary, outcome, &taken);
        if self.role_records.unsaved() {
            actions.push(self.save_waiting_removals());
        }
        let not_taken = self.keep_role_refusals(member, outcome, in_summary);
        (actions, not_taken)
    }

    fn leaving_roles_answered(
        &mut self,
        member: NonZeroU64,
        in_summary: bool,
        outcome: &SyncOutcome,
        taken: &[NonZeroU64],
    ) {
        let SyncOutcome::Answered {
            given,
            taken: results,
            ..
        } = outcome
        else {
            (self.role_records).forget_member_roles(|of, _| of == member);
            return;
        };
        // While a sync that gives the role again is on its way, the role still leaves after it.
        let gone: Vec<NonZeroU64> = (taken.iter().copied())
            .filter(|&role| !self.role_queue.gives(member, role))
            .collect();
        let kept: Vec<NonZeroU64> = (self.role_records.leaving_roles(member))
            .filter(|&role| self.given_to_keep(member, role, given))
            .collect();
        (self.role_records).forget_member_roles(|of, role| {
            of == member && (gone.contains(&role) || kept.contains(&role))
        });
        if in_summary {
            self.keep_dropped_not_taken(member, taken);
        }
        for (role, result) in results {
            let failed = *result == RoleResult::Failed;
            (self.role_records).removal_answered(member, *role, failed);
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
                    && self.role_records.given.contains(&(link.uuid, role))
            })
    }

    fn join_roles_answered(
        &mut self,
        member: NonZeroU64,
        given: &[NonZeroU64],
        taken: &[NonZeroU64],
    ) {
        let Some(uuid) = self.links.of_discord(member).map(|link| link.uuid) else {
            return;
        };
        let given: Vec<NonZeroU64> = (given.iter().copied())
            .filter(|&role| self.role_records.giving.contains(&(member, role)))
            .collect();
        let records = &mut self.role_records.given;
        records.retain(|(owner, role)| *owner != uuid || !taken.contains(role));
        let new: Vec<(PlayerUuid, NonZeroU64)> = (self.settings.join_roles().iter())
            .filter(|role| given.contains(role))
            .map(|&role| (uuid, role))
            .filter(|record| !records.contains(record))
            .collect();
        records.extend(new);
    }

    // The dropped roles that Discord did not take from this member become leaving roles of their
    // own, because the end of the run clears the roles that it drops. The answer leaves out a role
    // that the bot could not change.
    fn keep_dropped_not_taken(&mut self, member: NonZeroU64, taken: &[NonZeroU64]) {
        let Some(link) = self.links.of_discord(member) else {
            return;
        };
        let reach = self.bot_reach();
        let kept: Vec<NonZeroU64> = (self.role_records.run_dropped.iter().copied())
            .filter(|role| !taken.contains(role) && !reach.deleted(*role))
            .filter(|&role| {
                // A join role that no answer counts as given yet is still the bridge's to take.
                self.link_gives(link, role) != Some(true)
                    || (self.gives_as_join_role(link, role)
                        && !self.role_records.given.contains(&(link.uuid, role)))
            })
            .collect();
        (self.role_records).keep_member_roles(member, &kept, None);
    }
}
