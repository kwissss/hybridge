use std::collections::VecDeque;
use std::num::NonZeroU64;

use super::member_sync::Pending;
use super::{Action, Core, MemberSync};

// The role sync queue between the core and the role worker holds this many jobs. The core sends
// no more than fit, so it never waits for the queue, and Discord's rate limits, which hold up the
// role worker, hold up no chat line.
pub const ROLE_QUEUE: usize = 256;

// The role jobs that wait in the core for room in the role sync queue, oldest first, and the
// jobs that the queue holds or runs. A member has at most one waiting sync, and at
// most one read of each kind waits, so the jobs that wait stay bounded by the links.
#[derive(Default)]
pub(super) struct RoleQueue {
    waiting: VecDeque<Action>,
    // The role worker runs them in this order. None for a read, and for a sync that Discord
    // answered.
    sent: VecDeque<Option<MemberSync>>,
}

impl RoleQueue {
    pub(super) fn job_done(&mut self) {
        self.sent.pop_front();
    }

    pub(super) fn answered(&mut self, member: NonZeroU64) {
        let sent = (self.sent.iter_mut())
            .find(|sync| sync.as_ref().is_some_and(|sync| sync.member == member));
        if let Some(sync) = sent {
            *sync = None;
        }
    }

    // What the last sync without an answer does to this role of the member.
    pub(super) fn pending(&self, member: NonZeroU64, role: NonZeroU64) -> Option<Pending> {
        self.unanswered(member, role).last()
    }

    // Whether a sync without an answer gives the member this role.
    pub(super) fn gives(&self, member: NonZeroU64, role: NonZeroU64) -> bool {
        (self.unanswered(member, role)).any(|pending| pending == Pending::Give)
    }

    // What each sync without an answer does to this role of the member, oldest first.
    fn unanswered(&self, member: NonZeroU64, role: NonZeroU64) -> impl Iterator<Item = Pending> {
        let waiting = self.waiting.iter().filter_map(|job| match job {
            Action::SyncRoles(sync) => Some(sync),
            _ => None,
        });
        (self.sent.iter().flatten().chain(waiting))
            .filter(move |sync| sync.member == member)
            .filter_map(move |sync| sync.pending(role))
    }

    // A role job keeps its place among the actions while the queue has room and no job waits
    // before it. The other role jobs wait.
    fn admit(&mut self, actions: Vec<Action>) -> Vec<Action> {
        let mut out = Vec::with_capacity(actions.len());
        for action in actions {
            if !is_role_job(&action) {
                out.push(action);
            } else if self.waiting.is_empty() && self.sent.len() < ROLE_QUEUE {
                self.job_sent(&action);
                out.push(action);
            } else {
                self.wait(action);
            }
        }
        out
    }

    // The oldest waiting job while the queue has room. The job takes its place in the queue only
    // with `job_sent`, because the check of the bot's reach can leave nothing of it.
    fn next_waiting(&mut self) -> Option<Action> {
        (self.sent.len() < ROLE_QUEUE)
            .then(|| self.waiting.pop_front())
            .flatten()
    }

    fn job_sent(&mut self, job: &Action) {
        self.sent.push_back(match job {
            Action::SyncRoles(sync) => Some(sync.clone()),
            _ => None,
        });
    }

    // A later sync of a member joins the member's waiting sync. A read of the nicknames reads after
    // the role syncs before it, so a repeated one moves to the end. A read of the linked members
    // goes ahead of every waiting sync, because the syncs behind it can join those.
    fn wait(&mut self, job: Action) {
        match job {
            Action::SyncRoles(sync) => {
                let earlier = self.waiting.iter_mut().find_map(|waiting| match waiting {
                    Action::SyncRoles(earlier) if earlier.member == sync.member => Some(earlier),
                    _ => None,
                });
                match earlier {
                    Some(earlier) => earlier.join(sync),
                    None => self.waiting.push_back(Action::SyncRoles(sync)),
                }
            }
            Action::ReadLinkedMembers { .. } => {
                self.waiting
                    .retain(|waiting| !matches!(waiting, Action::ReadLinkedMembers { .. }));
                self.waiting.push_front(job);
            }
            read => {
                self.waiting
                    .retain(|waiting| !matches!(waiting, Action::ReadNicknames { .. }));
                self.waiting.push_back(read);
            }
        }
    }
}

impl Core {
    // The one step of the outbox for the role jobs of an event. It gives back the other actions
    // and the role jobs that leave now, with the waiting jobs that have room and the save of
    // their leaving roles.
    pub(super) fn queue_role_jobs(&mut self, actions: Vec<Action>) -> Vec<Action> {
        // Before the queue, because only an answer of the role worker frees a place there, so a
        // job that takes a place and does not go would hold it until a restart.
        let actions = named_reads(self.within_reach(actions));
        let mut actions = self.role_queue.admit(actions);
        self.role_records.removals_queued();
        actions.extend(self.released_role_jobs());
        actions
    }

    // The jobs that waited go out after the event's actions. The bot's role and permissions can
    // change while a job waits, so it passes `within_reach` again, and a job that does not go
    // takes no place in the queue.
    fn released_role_jobs(&mut self) -> Vec<Action> {
        let mut released = Vec::new();
        // Each save holds all the leaving roles, so the last one stands for the others.
        let mut save = None;
        while let Some(job) = self.role_queue.next_waiting() {
            save = self.keep_removals(&job).or(save);
            if self.server_left() {
                continue;
            }
            if let Some(job) = self.within_reach(vec![job]).pop() {
                self.role_queue.job_sent(&job);
                released.push(job);
            }
        }
        released.extend(save);
        released
    }
}

// A read of the linked members names the members whose role syncs leave with it. One without such
// a sync would be a request for nothing.
fn named_reads(mut actions: Vec<Action>) -> Vec<Action> {
    let mut synced = Vec::new();
    for action in &actions {
        if let Action::SyncRoles(sync) = action
            && sync.changes_anything()
            && !synced.contains(&sync.member)
        {
            synced.push(sync.member);
        }
    }
    actions.retain_mut(|action| match action {
        Action::ReadLinkedMembers { members, .. } => {
            members.clone_from(&synced);
            !members.is_empty()
        }
        _ => true,
    });
    actions
}

fn is_role_job(action: &Action) -> bool {
    matches!(
        action,
        Action::SyncRoles { .. } | Action::ReadLinkedMembers { .. } | Action::ReadNicknames { .. }
    )
}
