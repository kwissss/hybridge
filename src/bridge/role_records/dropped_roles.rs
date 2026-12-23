use std::num::NonZeroU64;

use super::RoleRecords;
use crate::bridge::sync_runs::RunKind;
use crate::bridge::{Action, Core, Link};

impl RoleRecords {
    // Whether one of the roles did not wait before.
    fn keep_dropped(&mut self, dropped: &[NonZeroU64]) -> bool {
        let before = self.leaving.dropped.len();
        for role in dropped {
            if !self.leaving.dropped.contains(role) {
                self.leaving.dropped.push(*role);
            }
        }
        self.leaving.dropped.len() != before
    }

    // Whether one of the roles waited.
    fn forget_dropped(&mut self, dropped: &[NonZeroU64]) -> bool {
        let before = self.leaving.dropped.len();
        self.leaving.dropped.retain(|role| !dropped.contains(role));
        self.leaving.dropped.len() != before
    }

    pub(in crate::bridge) fn dropped(&self) -> &[NonZeroU64] {
        &self.leaving.dropped
    }

    // The roles that the running role sync removes, which a new run carries over.
    pub(in crate::bridge) fn run_dropped(&self) -> &[NonZeroU64] {
        &self.run_dropped
    }
}

// The dropped roles: the roles that the bridge no longer manages and that must leave every
// linked member. A sync run takes them, and a member whom it leaves with one keeps it as a
// leaving role of their own.
impl Core {
    // The roles that a new run takes, with those of the run that it replaces. A crash gives no
    // time to save, so the roles wait from before the first job until the run ends.
    pub(in crate::bridge) fn run_takes_dropped(
        &mut self,
        kind: RunKind,
        dropped: &[NonZeroU64],
    ) -> Option<Action> {
        // An admin can set a dropped role again while the run goes on.
        let managed: Vec<NonZeroU64> = self.settings.managed_roles().collect();
        let records = &mut self.role_records;
        let mut run = std::mem::take(&mut records.run_dropped);
        let mut to_save = false;
        // A nicknames run removes no role, so the roles that the replaced run would drop wait for
        // the next role sync.
        if kind == RunKind::Nicknames {
            to_save = records.keep_dropped(&std::mem::take(&mut run));
        }
        for role in dropped {
            if !run.contains(role) {
                run.push(*role);
            }
        }
        run.retain(|role| !managed.contains(role));
        to_save |= records.forget_dropped(&managed);
        to_save |= records.keep_dropped(&run);
        records.run_dropped = run;
        to_save.then(|| self.save_waiting_removals())
    }

    // A role sync run is a full sync for each member that it reaches, so the roles that failed for
    // them go again.
    pub(in crate::bridge) fn run_syncs(&mut self, link: Link) -> Vec<Action> {
        (self.role_records.failed).retain(|&(of, _)| of != link.discord);
        let dropped = self.role_records.run_dropped.clone();
        self.sync_links(&[link], &dropped)
    }

    // The run has nothing to sync for this member. `save_passed_over` gives the save, one for
    // all the members in a row.
    pub(in crate::bridge) fn run_passes_over(&mut self, member: NonZeroU64) {
        if self.links.of_discord(member).is_none() {
            return;
        }
        let records = &mut self.role_records;
        let dropped = records.run_dropped.clone();
        records.passed_over |= records.keep_member_roles(member, &dropped, None);
    }

    // The run waits for a member's answer now, or it is at its end.
    pub(in crate::bridge) fn save_passed_over(&mut self) -> Option<Action> {
        (std::mem::take(&mut self.role_records.passed_over)).then(|| self.save_waiting_removals())
    }

    // The dropped roles of a stopped run wait for the next sync, as leaving roles of the members
    // that it did not reach and of the member in flight. An admin can drop one of these roles
    // again before the run ends, so the end clears none.
    pub(in crate::bridge) fn run_stopped(&mut self, keeping: &[NonZeroU64]) -> Option<Action> {
        let records = &mut self.role_records;
        let dropped = std::mem::take(&mut records.run_dropped);
        if dropped.is_empty() {
            return None;
        }
        records.forget_dropped(&dropped);
        for member in keeping {
            records.keep_member_roles(*member, &dropped, None);
        }
        Some(self.save_waiting_removals())
    }

    // Each member has the dropped roles gone or as leaving roles of their own now.
    pub(in crate::bridge) fn run_ended(&mut self) -> Option<Action> {
        let dropped = std::mem::take(&mut self.role_records.run_dropped);
        (self.role_records.forget_dropped(&dropped)).then(|| self.save_waiting_removals())
    }

    // Without Manage Roles, the dropped roles wait for it. An admin can drop a role again after
    // setting it during a run, so the end of the run must not clear it.
    pub(in crate::bridge) fn keep_dropped_for_later(
        &mut self,
        dropped: &[NonZeroU64],
    ) -> Option<Action> {
        let managed: Vec<NonZeroU64> = self.settings.managed_roles().collect();
        (self.role_records.run_dropped).retain(|role| !managed.contains(role));
        if dropped.is_empty() {
            return None;
        }
        self.role_records.keep_dropped(dropped);
        Some(self.save_waiting_removals())
    }

    // Before the first role job of a full sync that takes these roles, each linked member gets
    // them as leaving roles of their own, so each answer ends its own.
    pub(in crate::bridge) fn keep_dropped_for_links(
        &mut self,
        dropped: &[NonZeroU64],
    ) -> Option<Action> {
        if dropped.is_empty() {
            return None;
        }
        self.role_records.forget_dropped(dropped);
        for link in self.links.all() {
            (self.role_records).keep_member_roles(link.discord, dropped, None);
        }
        Some(self.save_waiting_removals())
    }
}
