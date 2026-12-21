use std::collections::VecDeque;

use super::{Action, Core, sync_reasons};

// The role sync queue between the core and the role worker holds this many jobs. The core sends
// no more than fit, so it never waits for the queue, and Discord's rate limits, which hold up the
// role worker, hold up no chat line.
pub const ROLE_QUEUE: usize = 256;

// The role jobs that wait in the core for room in the role sync queue, oldest first, and how
// many jobs the queue holds or runs. A member has at most one waiting sync and one waiting read,
// so the jobs that wait stay bounded by the links.
#[derive(Default)]
pub(super) struct RoleQueue {
    waiting: VecDeque<Action>,
    queued: usize,
}

impl Core {
    pub(super) fn role_job_done(&mut self) {
        self.role_queue.queued = self.role_queue.queued.saturating_sub(1);
    }

    // A role job keeps its place among the actions while the queue has room and no job waits
    // before it. The jobs that waited go out after the event's actions.
    pub(super) fn queue_role_jobs(&mut self, actions: Vec<Action>) -> Vec<Action> {
        let queue = &mut self.role_queue;
        let mut out = Vec::with_capacity(actions.len());
        for action in actions {
            if !is_role_job(&action) {
                out.push(action);
            } else if queue.waiting.is_empty() && queue.queued < ROLE_QUEUE {
                queue.queued += 1;
                out.push(action);
            } else {
                queue.wait(action);
            }
        }
        while queue.queued < ROLE_QUEUE
            && let Some(job) = queue.waiting.pop_front()
        {
            queue.queued += 1;
            out.push(job);
        }
        out
    }
}

impl RoleQueue {
    // A later sync of a member joins the member's waiting sync, with the later sync's roles
    // winning, as if both ran one after the other, and with both reasons. A read reads after the
    // role syncs before it, so a repeated read moves to the end.
    fn wait(&mut self, job: Action) {
        match job {
            Action::SyncRoles {
                channel,
                member,
                add,
                remove,
                nickname,
                roles_out_of_reach,
                in_run,
                reason,
            } => {
                let earlier = self.waiting.iter_mut().find_map(|waiting| match waiting {
                    Action::SyncRoles {
                        member: waiting_member,
                        add,
                        remove,
                        nickname,
                        roles_out_of_reach,
                        in_run,
                        reason,
                        ..
                    } if *waiting_member == member => {
                        Some((add, remove, nickname, roles_out_of_reach, in_run, reason))
                    }
                    _ => None,
                });
                let Some((
                    earlier_add,
                    earlier_remove,
                    earlier_nickname,
                    earlier_roles_out_of_reach,
                    earlier_in_run,
                    earlier_reason,
                )) = earlier
                else {
                    self.waiting.push_back(Action::SyncRoles {
                        channel,
                        member,
                        add,
                        remove,
                        nickname,
                        roles_out_of_reach,
                        in_run,
                        reason,
                    });
                    return;
                };
                earlier_add.retain(|role| !remove.contains(role));
                earlier_remove.retain(|role| !add.contains(role));
                for (roles, earlier) in [(add, earlier_add), (remove, earlier_remove)] {
                    for role in roles {
                        if !earlier.contains(&role) {
                            earlier.push(role);
                        }
                    }
                }
                if nickname.is_some() {
                    *earlier_nickname = nickname;
                    *earlier_roles_out_of_reach = roles_out_of_reach;
                }
                *earlier_in_run |= in_run;
                sync_reasons::join(earlier_reason, reason);
            }
            read => {
                self.waiting.retain(|waiting| !same_read(waiting, &read));
                self.waiting.push_back(read);
            }
        }
    }
}

fn is_role_job(action: &Action) -> bool {
    matches!(
        action,
        Action::SyncRoles { .. } | Action::ReadMemberRoles { .. } | Action::ReadNicknames { .. }
    )
}

fn same_read(waiting: &Action, read: &Action) -> bool {
    match (waiting, read) {
        (Action::ReadMemberRoles { member, .. }, Action::ReadMemberRoles { member: other, .. }) => {
            member == other
        }
        (Action::ReadNicknames { .. }, Action::ReadNicknames { .. }) => true,
        _ => false,
    }
}
