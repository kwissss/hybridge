use std::collections::VecDeque;
use std::num::NonZeroU64;

use super::answer_style::plural;
use super::cards::{GREEN, YELLOW};
use super::disabled::Feature;
use super::log_entry::LogEntry;
use super::panel_pages::{Answer, Area};
use super::panel_view::{Block, Style, page_button};
use super::role_answers::Failure;
use super::{Action, Core, Mark, NicknameResult, SyncOutcome};

// A summary names at most this many members and roles for each reason, so it fits in a card.
const NAMED: usize = 10;
// The characters of the refusals in an entry. A member can have many refused roles, and the card
// holds 4,000 with the other facts.
const REFUSALS: usize = 2400;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum RunKind {
    Nicknames,
    Roles,
}

// The words of a run's entry, summary, and progress.
struct RunWords {
    icon: Mark,
    finished: &'static str,
    stopped: &'static str,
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
                icon: Mark::PageNicknames,
                finished: "Nickname sync finished",
                stopped: "Nickname sync stopped",
                synced: "Renamed",
                kept: "nickname",
                progress: "Renaming members…",
            },
            RunKind::Roles => RunWords {
                icon: Mark::PageRoleSync,
                finished: "Role sync finished",
                stopped: "Role sync stopped",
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
        let mut run = SyncRun::new(kind);
        if let Some(replaced) = self.role_sync.run.take().filter(SyncRun::running) {
            run.stale = replaced.current.is_some();
            run.current = replaced.current;
        }
        actions.extend(self.run_takes_dropped(kind, dropped));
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
        // The entry counts them only when no newer run took over.
        run.not_reached = 0;
        let run = self.role_sync.run.as_ref()?;
        Some(self.summary_entry(run))
    }

    // The summary leaves out a refused removal of a role that the member should have again.
    fn forget_undone_removals(&mut self) {
        let Some(mut run) = self.role_sync.run.take() else {
            return;
        };
        let failures = run.failed.len();
        run.failed.retain_mut(|(member, failure)| {
            let Failure::Roles { not_taken, .. } = failure else {
                return true;
            };
            self.forget_undone_refusals(*member, not_taken);
            failure.failed_otherwise() || failure.refused().next().is_some()
        });
        run.done += failures - run.failed.len();
        self.role_sync.run = Some(run);
    }

    fn sync_next(&mut self) -> Vec<Action> {
        let mut actions = Vec::new();
        loop {
            let Some(run) = self.role_sync.run.as_mut() else {
                return actions;
            };
            let going = run.current.is_some();
            if going || run.to_sync.is_empty() {
                actions.extend(self.save_passed_over());
            }
            if going {
                return actions;
            }
            let run = self.role_sync.run.as_mut().expect("the run is still there");
            let Some(member) = run.to_sync.pop_front() else {
                actions.extend(self.sync_run_ended());
                return actions;
            };
            let kind = run.kind;
            let mut sync = self.member_sync(kind, member);
            let found = sync.iter_mut().find_map(|action| match action {
                Action::SyncRoles(sync) => Some(sync),
                _ => None,
            });
            let run = self.role_sync.run.as_mut().expect("the run is still there");
            match found {
                Some(sync) => {
                    sync.in_run = true;
                    run.current = Some(member);
                }
                // Nothing to sync, such as for a member who unlinked since the start.
                None => {
                    run.total -= 1;
                    self.run_passes_over(member);
                }
            }
            actions.extend(sync);
        }
    }

    fn member_sync(&mut self, kind: RunKind, member: NonZeroU64) -> Vec<Action> {
        let Some(link) = self.links.of_discord(member).cloned() else {
            return vec![];
        };
        match kind {
            RunKind::Roles => self.run_syncs(link),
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

    fn stop_sync_run(&mut self) -> Vec<Action> {
        let Some(run) = self.role_sync.run.as_mut().filter(|run| run.running()) else {
            return vec![];
        };
        run.stopped = true;
        run.not_reached += run.to_sync.len();
        let mut keeping: Vec<NonZeroU64> = run.to_sync.drain(..).collect();
        keeping.extend(run.current);
        self.run_stopped(&keeping).into_iter().collect()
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
        let mut actions: Vec<Action> = self.run_ended().into_iter().collect();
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
        let words = run.kind.words();
        let (header, color) = match run.stopped {
            true => (words.stopped, YELLOW),
            false if run.failed.is_empty() => (words.finished, GREEN),
            false => (words.finished, YELLOW),
        };
        let refusals = self.refusals(run);
        let to_do = (!refusals.is_empty()).then_some("Change these roles by hand.");
        let not_reached = (run.not_reached > 0).then_some(run.not_reached);
        Action::audit(
            LogEntry::new(words.icon, header, color)
                .fact("Members checked", run.done + run.failed.len())
                .fact_if(
                    "Not on the server",
                    self.failed_names(run, Failure::not_on_server),
                )
                .fact("Refused by Discord", refusals)
                .fact_if(
                    "Not changed",
                    self.failed_names(run, Failure::failed_otherwise),
                )
                .fact_if("Not reached", not_reached)
                .fact_if("What to do", to_do),
        )
    }

    // One line for each member, such as `<@&31> for <@7> (Steve)`.
    fn refusals(&self, run: &SyncRun) -> String {
        let refused: Vec<String> = (run.failed.iter())
            .filter(|(_, failure)| failure.refused().next().is_some())
            .map(|(member, failure)| {
                let roles: Vec<String> = (failure.refused())
                    .map(|role| format!("<@&{role}>"))
                    .collect();
                let link = self.links.of_discord(*member);
                let name =
                    link.map_or_else(String::new, |link| format!(" ({})", self.link_name(link)));
                format!("{} for <@{member}>{name}", roles.join(", "))
            })
            .collect();
        let mut length = 0;
        let fits = (refused.iter().take(NAMED))
            .take_while(|line| {
                length += line.chars().count();
                length <= REFUSALS
            })
            .count();
        let mut lines = refused[..fits].to_vec();
        if fits < refused.len() {
            lines.push(format!("and {} more", refused.len() - fits));
        }
        lines.join("\n")
    }

    fn failed_names(&self, run: &SyncRun, wanted: fn(&Failure) -> bool) -> Option<String> {
        self.synced_names(
            (run.failed.iter())
                .filter(|(_, failure)| wanted(failure))
                .map(|(member, _)| *member),
        )
    }

    fn sync_summary(&self, run: &SyncRun) -> String {
        let members = plural(run.done as u64, "member");
        let words = run.kind.words();
        let mut first = format!("{} {members}.", words.synced);
        if run.stopped {
            first = format!("Stopped. {first}");
        }
        let mut lines = vec![first];
        let failed = |wanted| self.failed_names(run, wanted);
        if let Some(names) = failed(Failure::not_on_server) {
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
        if let Some(names) = failed(Failure::failed_otherwise) {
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

    // Whether the running run counts this member's answer, so its summary names a refusal.
    pub(super) fn run_counts(&self, member: NonZeroU64) -> bool {
        (self.role_sync.run.as_ref()).is_some_and(|run| run.counts(member))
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

pub(super) fn first_named(names: Vec<String>) -> String {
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
            total: 0,
            done: 0,
            failed: Vec::new(),
            not_reached: 0,
            stopped: false,
        }
    }
}
