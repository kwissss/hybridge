use std::collections::VecDeque;
use std::num::NonZeroU64;

use super::answer_style::plural;
use super::cards::{GREEN, YELLOW};
use super::disabled::Feature;
use super::panel_pages::{Answer, Area};
use super::panel_view::{Block, Style, page_button};
use super::role_answers::Failure;
use super::{Action, Card, Core, NicknameResult, SyncOutcome};

// A summary names at most this many members and roles for each reason, so it fits in a card.
const NAMED: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum RunKind {
    Nicknames,
    Roles,
}

// The words of a run's audit entry, summary, and progress.
struct RunWords {
    title: &'static str,
    // Before the members whom the run synced.
    synced: &'static str,
    // What a member whom the run did not reach keeps.
    kept: &'static str,
    progress: &'static str,
}

impl RunKind {
    fn words(self) -> RunWords {
        match self {
            RunKind::Nicknames => RunWords {
                title: "Nickname sync",
                synced: "Renamed",
                kept: "nickname",
                progress: "Renaming members…",
            },
            RunKind::Roles => RunWords {
                title: "Role sync",
                synced: "Synced the roles of",
                kept: "roles",
                progress: "Syncing roles…",
            },
        }
    }
}

// The role sync or the nickname sync of many linked members, one member at a time, so a Stop
// leaves the rest as they are until the next sync. Members by Discord ID.
pub(super) struct SyncRun {
    kind: RunKind,
    to_sync: VecDeque<NonZeroU64>,
    // The member whose sync waits for Discord's answer.
    current: Option<NonZeroU64>,
    // The member in flight belongs to the run that this one replaced, so its answer counts for
    // nothing.
    stale: bool,
    // The roles that the bridge no longer manages, which leave each member.
    dropped: Vec<NonZeroU64>,
    total: usize,
    done: usize,
    failed: Vec<(NonZeroU64, Failure)>,
    not_reached: usize,
    stopped: bool,
}

impl SyncRun {
    pub(super) fn running(&self) -> bool {
        self.current.is_some() || !self.to_sync.is_empty()
    }

    // A run that started over leaves out the answer to the job of the run before.
    fn counts(&self, member: NonZeroU64) -> bool {
        self.current == Some(member) && !self.stale
    }

    fn forget_managed(&mut self, managed: &[NonZeroU64]) {
        self.dropped.retain(|role| !managed.contains(role));
    }
}

impl Core {
    // A run that is still going starts over with these members, so each member gets the newest
    // settings.
    pub(super) fn start_sync_run(
        &mut self,
        kind: RunKind,
        members: Vec<NonZeroU64>,
        dropped: &[NonZeroU64],
    ) -> Vec<Action> {
        if members.is_empty() {
            return vec![];
        }
        let mut actions: Vec<Action> = self.replaced_run_refusals().into_iter().collect();
        let mut to_save = false;
        let mut run = match self.role_sync.run.take().filter(SyncRun::running) {
            // A nicknames run removes no role, so the roles that the replaced run would drop
            // wait for the next role sync.
            Some(run) if kind == RunKind::Nicknames && !run.dropped.is_empty() => {
                to_save = self.waiting_removals.keep_dropped(&run.dropped);
                SyncRun {
                    stale: run.current.is_some(),
                    current: run.current,
                    ..SyncRun::new(kind)
                }
            }
            Some(run) => SyncRun {
                stale: run.current.is_some(),
                current: run.current,
                dropped: run.dropped,
                ..SyncRun::new(kind)
            },
            None => SyncRun::new(kind),
        };
        for role in dropped {
            if !run.dropped.contains(role) {
                run.dropped.push(*role);
            }
        }
        // An admin can set a dropped role again while the run goes on.
        let managed: Vec<NonZeroU64> = self.settings.managed_roles().collect();
        run.forget_managed(&managed);
        to_save |= self.waiting_removals.forget_dropped(&managed);
        // A crash gives no time to save, so the roles wait from before the first job until the
        // run ends.
        to_save |= self.waiting_removals.keep_dropped(&run.dropped);
        if to_save {
            actions.push(self.save_waiting_removals());
        }
        run.total = members.len();
        run.to_sync = members.into();
        self.role_sync.run = Some(run);
        actions.extend(self.sync_next());
        actions
    }

    // The new run sends no refused role again, so only the summary of the replaced run names it.
    fn replaced_run_refusals(&mut self) -> Option<Action> {
        // The summary of a run that ended named its refusals already.
        if !self.sync_running() {
            return None;
        }
        self.forget_undone_removals();
        let refused = |(_, why): &(NonZeroU64, Failure)| why.refused().next().is_some();
        let run = (self.role_sync.run.as_mut()).filter(|run| run.failed.iter().any(refused))?;
        run.stopped = true;
        let run = self.role_sync.run.as_ref()?;
        Some(self.summary_entry(run))
    }

    // The summary leaves out a refused removal of a role that the member should have again. No
    // notice names it then, so its record goes too, and a later removal asks Discord again.
    fn forget_undone_removals(&mut self) {
        let Some(mut run) = self.role_sync.run.take() else {
            return;
        };
        let failures = run.failed.len();
        run.failed.retain_mut(|(member, failure)| {
            let Failure::Roles { not_taken, .. } = failure else {
                return true;
            };
            let undone: Vec<NonZeroU64> = (not_taken.iter().copied())
                .filter(|&role| self.should_have(*member, role))
                .collect();
            not_taken.retain(|role| !undone.contains(role));
            (self.role_sync.refused_roles)
                .retain(|(of, role)| of != member || !undone.contains(role));
            matches!(failure, Failure::Roles { failed: true, .. })
                || failure.refused().next().is_some()
        });
        run.done += failures - run.failed.len();
        self.role_sync.run = Some(run);
    }

    fn sync_next(&mut self) -> Vec<Action> {
        let mut actions = Vec::new();
        let mut kept = false;
        loop {
            let Some(run) = self.role_sync.run.as_mut() else {
                return actions;
            };
            let going = run.current.is_some();
            if kept && (going || run.to_sync.is_empty()) {
                actions.push(self.save_waiting_removals());
            }
            if going {
                return actions;
            }
            let run = self.role_sync.run.as_mut().expect("the run is still there");
            let Some(member) = run.to_sync.pop_front() else {
                actions.extend(self.sync_run_ended());
                return actions;
            };
            let (kind, dropped) = (run.kind, run.dropped.clone());
            let mut sync = self.member_sync(kind, member, &dropped);
            let found = sync.iter_mut().find_map(|action| match action {
                Action::SyncRoles { in_run, .. } => Some(in_run),
                _ => None,
            });
            let run = self.role_sync.run.as_mut().expect("the run is still there");
            match found {
                Some(in_run) => {
                    *in_run = true;
                    run.current = Some(member);
                }
                // Nothing to sync, such as for a member who unlinked since the start.
                None => {
                    run.total -= 1;
                    if self.links.of_discord(member).is_some() && !dropped.is_empty() {
                        kept |= (self.waiting_removals).keep_member_roles(member, &dropped, None);
                    }
                }
            }
            actions.extend(sync);
        }
    }

    fn member_sync(
        &mut self,
        kind: RunKind,
        member: NonZeroU64,
        dropped: &[NonZeroU64],
    ) -> Vec<Action> {
        let Some(link) = self.links.of_discord(member).cloned() else {
            return vec![];
        };
        match kind {
            RunKind::Roles => {
                self.waiting_removals.try_member_again(member);
                self.sync_links(&[link], dropped)
            }
            // Every link syncs again once the bot has the permission back.
            RunKind::Nicknames if !self.can_run(Feature::NicknameSync) => vec![],
            RunKind::Nicknames => vec![self.sync_nickname(member, &link)],
        }
    }

    pub(super) fn member_synced(
        &mut self,
        member: NonZeroU64,
        outcome: &SyncOutcome,
    ) -> Vec<Action> {
        let Some(run) = self
            .role_sync
            .run
            .as_mut()
            .filter(|run| run.current == Some(member))
        else {
            return vec![];
        };
        run.current = None;
        if !std::mem::take(&mut run.stale) {
            let renamed = !matches!(
                outcome,
                SyncOutcome::Answered {
                    nickname: NicknameResult::Refused | NicknameResult::Kept,
                    ..
                }
            );
            // A member who keeps their nickname counts as synced in a role sync, and a nickname
            // sync leaves them out of its count.
            match Failure::of(outcome) {
                Some(failure) => run.failed.push((member, failure)),
                None if renamed || run.kind == RunKind::Roles => run.done += 1,
                None => run.total -= 1,
            }
        }
        self.sync_next()
    }

    // The dropped roles that Discord did not take from this member become leaving roles of their
    // own, because the end of the run clears the roles that it drops. The answer leaves out a role
    // that the bot could not change.
    pub(super) fn keep_dropped_not_taken(&mut self, member: NonZeroU64, taken: &[NonZeroU64]) {
        let Some(run) = self.role_sync.run.as_ref().filter(|run| run.counts(member)) else {
            return;
        };
        let Some(link) = self.links.of_discord(member) else {
            return;
        };
        let reach = self.bot_reach();
        let kept: Vec<NonZeroU64> = (run.dropped.iter().copied())
            .filter(|role| !taken.contains(role) && !reach.deleted(*role))
            .filter(|&role| {
                // A join role that no answer counts as given yet is still the bridge's to take.
                self.link_gives(link, role) != Some(true)
                    || (self.gives_as_join_role(link, role)
                        && !self.role_sync.given.contains(&(link.uuid, role)))
            })
            .collect();
        (self.waiting_removals).keep_member_roles(member, &kept, None);
    }

    // The roles that the run would drop wait for the next sync, as the members not reached do.
    // The member in flight keeps theirs until the answer.
    fn stop_sync_run(&mut self) -> Vec<Action> {
        let Some(run) = self.role_sync.run.as_mut().filter(|run| run.running()) else {
            return vec![];
        };
        run.stopped = true;
        run.not_reached += run.to_sync.len();
        let mut keeping: Vec<NonZeroU64> = run.to_sync.drain(..).collect();
        keeping.extend(run.current);
        // An admin can drop one of these roles again before the run ends, so the end clears none.
        let dropped = std::mem::take(&mut run.dropped);
        if !dropped.is_empty() {
            self.waiting_removals.forget_dropped(&dropped);
            for member in keeping {
                self.waiting_removals
                    .keep_member_roles(member, &dropped, None);
            }
            return vec![self.save_waiting_removals()];
        }
        vec![]
    }

    // The answer to a sync in flight can be missing once the bot left the server, so the run ends
    // without it.
    pub(super) fn cut_sync_run(&mut self) -> Vec<Action> {
        let Some(run) = self.role_sync.run.as_mut().filter(|run| run.running()) else {
            return vec![];
        };
        if let Some(member) = run.current.take()
            && !std::mem::take(&mut run.stale)
        {
            run.to_sync.push_front(member);
        }
        let mut actions = self.stop_sync_run();
        actions.extend(self.sync_run_ended());
        actions
    }

    fn sync_run_ended(&mut self) -> Vec<Action> {
        self.forget_undone_removals();
        let Some(run) = &self.role_sync.run else {
            return vec![];
        };
        let mut actions = Vec::new();
        if self.waiting_removals.forget_dropped(&run.dropped) {
            actions.push(self.save_waiting_removals());
        }
        let Some(run) = &self.role_sync.run else {
            return actions;
        };
        if run.total == 0 {
            self.role_sync.run = None;
            return actions;
        }
        actions.push(self.summary_entry(run));
        actions
    }

    fn summary_entry(&self, run: &SyncRun) -> Action {
        let color = if run.failed.is_empty() && !run.stopped {
            GREEN
        } else {
            YELLOW
        };
        let title = run.kind.words().title;
        let summary = self.sync_summary(run);
        Action::audit(Card::entry(color, None, title, &summary, &[], ""))
    }

    fn sync_summary(&self, run: &SyncRun) -> String {
        let members = plural(run.done as u64, "member");
        let words = run.kind.words();
        let mut first = format!("{} {members}.", words.synced);
        if run.stopped {
            first = format!("Stopped. {first}");
        }
        let mut lines = vec![first];
        let failed = |wanted: fn(&Failure) -> bool| {
            self.synced_names(
                run.failed
                    .iter()
                    .filter(|(_, failure)| wanted(failure))
                    .map(|(member, _)| *member),
            )
        };
        if let Some(names) = failed(|failure| matches!(failure, Failure::NotOnServer)) {
            lines.push(format!("-# Not on the Discord server: {names}."));
        }
        if let Some(names) = failed(|failure| failure.refused().next().is_some()) {
            let mut roles: Vec<NonZeroU64> = (run.failed.iter())
                .flat_map(|(_, failure)| failure.refused().copied())
                .collect();
            roles.sort_unstable();
            roles.dedup();
            let roles = first_named(roles.iter().map(|role| format!("<@&{role}>")).collect());
            lines.push(format!(
                "-# Discord refused to change {roles} for {names}. Change their roles by hand."
            ));
        }
        if let Some(names) =
            failed(|failure| matches!(failure, Failure::Roles { failed: true, .. }))
        {
            lines.push(format!(
                "-# Discord didn't take the changes for {names}. The next sync tries again."
            ));
        }
        if run.not_reached > 0 {
            let keep = if run.not_reached == 1 {
                "keeps"
            } else {
                "keep"
            };
            lines.push(format!(
                "-# {} not reached {keep} their old {} until the next sync.",
                plural(run.not_reached as u64, "member"),
                words.kept
            ));
        }
        lines.join("\n")
    }

    fn synced_names(&self, members: impl Iterator<Item = NonZeroU64>) -> Option<String> {
        let names: Vec<String> = members
            .map(|member| match self.links.of_discord(member) {
                Some(link) => self.link_name(link).to_string(),
                None => format!("<@{member}>"),
            })
            .collect();
        if names.is_empty() {
            return None;
        }
        Some(first_named(names))
    }

    pub(super) fn sync_run_blocks(&self, panel: NonZeroU64, area: Area) -> Vec<Block> {
        let Some(run) = &self.role_sync.run else {
            return vec![];
        };
        if !run.running() {
            return vec![Block::Text(self.sync_summary(run))];
        }
        if let (true, Some(member)) = (run.stopped, run.current) {
            let name = self.synced_names([member].into_iter()).unwrap_or_default();
            return vec![Block::Text(format!("Stopping after **{name}**…"))];
        }
        let done = run.done + run.failed.len();
        let progress = run.kind.words().progress;
        let text = format!("{progress} {done} of {} done.", run.total);
        vec![
            Block::Text(text),
            Block::Buttons(vec![page_button(
                panel,
                area,
                "stop",
                "Stop",
                Style::Danger,
            )]),
        ]
    }

    // An admin can drop a role again after setting it during a run, so the end of the run must not
    // clear it.
    pub(super) fn run_keeps_managed_roles(&mut self) {
        let managed: Vec<NonZeroU64> = self.settings.managed_roles().collect();
        if let Some(run) = self.role_sync.run.as_mut() {
            run.forget_managed(&managed);
        }
    }

    // Whether the running run counts this member's answer, so its summary names a refusal.
    pub(super) fn run_counts(&self, member: NonZeroU64) -> bool {
        (self.role_sync.run.as_ref()).is_some_and(|run| run.counts(member))
    }

    // The roles that the running role sync removes, which a new run carries over.
    pub(super) fn run_dropped(&self) -> &[NonZeroU64] {
        (self.role_sync.run.as_ref())
            .filter(|run| run.running())
            .map_or(&[], |run| run.dropped.as_slice())
    }

    // The preview left out the members with an exempt role, so its renames check none again.
    pub(super) fn renames_from_preview(&self, member: NonZeroU64) -> bool {
        (self.role_sync.run.as_ref())
            .is_some_and(|run| run.kind == RunKind::Nicknames && run.current == Some(member))
    }

    pub(super) fn sync_running(&self) -> bool {
        self.role_sync.run.as_ref().is_some_and(SyncRun::running)
    }

    pub(super) fn sync_run_control(&mut self, action: &str) -> Answer {
        if action == "stop" {
            return Answer::Redraw(self.stop_sync_run());
        }
        Answer::Redraw(vec![])
    }

    // The summary of the last run shows until a page of role sync opens again.
    pub(super) fn forget_ended_sync_run(&mut self) {
        self.role_sync.run.take_if(|run| !run.running());
    }
}

fn first_named(names: Vec<String>) -> String {
    let mut text = names[..names.len().min(NAMED)].join(", ");
    if names.len() > NAMED {
        text.push_str(&format!(", and {} more", names.len() - NAMED));
    }
    text
}

impl SyncRun {
    fn new(kind: RunKind) -> SyncRun {
        SyncRun {
            kind,
            to_sync: VecDeque::new(),
            current: None,
            stale: false,
            dropped: Vec::new(),
            total: 0,
            done: 0,
            failed: Vec::new(),
            not_reached: 0,
            stopped: false,
        }
    }
}
