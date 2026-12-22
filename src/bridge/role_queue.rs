use std::collections::{HashMap, VecDeque};
use std::num::NonZeroU64;

use super::{Action, PlayerUuid, sync_reasons};

// The role sync queue between the core and the role worker holds this many jobs. The core sends
// no more than fit, so it never waits for the queue, and Discord's rate limits, which hold up the
// role worker, hold up no chat line.
pub const ROLE_QUEUE: usize = 256;

// The role jobs that wait in the core for room in the role sync queue, oldest first, and the
// jobs that the queue holds or runs. A member has at most one waiting sync, and at
// most one read of the nicknames waits, so the jobs that wait stay bounded by the links.
#[derive(Default)]
pub(super) struct RoleQueue {
    waiting: VecDeque<Action>,
    // The role worker runs them in this order. None for a read, and for a sync that Discord
    // answered.
    sent: VecDeque<Option<SentSync>>,
    // The player of the removed link of each member whose roles leave after an unlink, while the
    // member's sync waits here.
    pub(super) unlinked: HashMap<NonZeroU64, PlayerUuid>,
}

pub(super) struct SentSync {
    member: NonZeroU64,
    add: Vec<NonZeroU64>,
    pub(super) remove: Vec<NonZeroU64>,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Pending {
    Give,
    Take,
}

impl RoleQueue {
    pub(super) fn job_done(&mut self) {
        self.sent.pop_front();
    }

    // The sync that Discord answered for the member.
    pub(super) fn answered(&mut self, member: NonZeroU64) -> Option<SentSync> {
        (self.sent.iter_mut())
            .find(|sync| sync.as_ref().is_some_and(|sync| sync.member == member))
            .and_then(Option::take)
    }

    // What the last sync without an answer does to this role of the member.
    pub(super) fn pending(&self, member: NonZeroU64, role: NonZeroU64) -> Option<Pending> {
        let sent = (self.sent.iter().flatten()).map(|sync| (sync.member, &sync.add, &sync.remove));
        let waiting = self.waiting.iter().filter_map(|job| match job {
            Action::SyncRoles {
                member,
                add,
                remove,
                ..
            } => Some((*member, add, remove)),
            _ => None,
        });
        (sent.chain(waiting))
            .filter(|(of, ..)| *of == member)
            .filter_map(|(_, add, remove)| {
                if add.contains(&role) {
                    Some(Pending::Give)
                } else {
                    remove.contains(&role).then_some(Pending::Take)
                }
            })
            .next_back()
    }

    // A role job keeps its place among the actions while the queue has room and no job waits
    // before it. The other role jobs wait.
    pub(super) fn admit(&mut self, actions: Vec<Action>) -> Vec<Action> {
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
    pub(super) fn next_waiting(&mut self) -> Option<Action> {
        (self.sent.len() < ROLE_QUEUE)
            .then(|| self.waiting.pop_front())
            .flatten()
    }

    pub(super) fn job_sent(&mut self, job: &Action) {
        self.sent.push_back(match job {
            Action::SyncRoles {
                member,
                add,
                remove,
                ..
            } => Some(SentSync {
                member: *member,
                add: add.clone(),
                remove: remove.clone(),
            }),
            _ => None,
        });
    }

    pub(super) fn forget_sent_unlinks(&mut self) {
        let Self {
            waiting, unlinked, ..
        } = self;
        unlinked.retain(|unlinked, _| {
            (waiting.iter())
                .any(|job| matches!(job, Action::SyncRoles { member, .. } if member == unlinked))
        });
    }

    // A later sync of a member joins the member's waiting sync, with the later sync's roles
    // winning, as if both ran one after the other, and with both reasons. A read reads after the
    // role syncs before it, so a repeated read moves to the end.
    fn wait(&mut self, job: Action) {
        match job {
            Action::SyncRoles {
                server,
                member,
                add,
                remove,
                nickname,
                roles_keeping_name,
                in_run,
                reason,
            } => {
                let earlier = self.waiting.iter_mut().find_map(|waiting| match waiting {
                    Action::SyncRoles {
                        member: waiting_member,
                        add,
                        remove,
                        nickname,
                        roles_keeping_name,
                        in_run,
                        reason,
                        ..
                    } if *waiting_member == member => {
                        Some((add, remove, nickname, roles_keeping_name, in_run, reason))
                    }
                    _ => None,
                });
                let Some((
                    earlier_add,
                    earlier_remove,
                    earlier_nickname,
                    earlier_roles_keeping_name,
                    earlier_in_run,
                    earlier_reason,
                )) = earlier
                else {
                    self.waiting.push_back(Action::SyncRoles {
                        server,
                        member,
                        add,
                        remove,
                        nickname,
                        roles_keeping_name,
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
                    *earlier_roles_keeping_name = roles_keeping_name;
                }
                *earlier_in_run |= in_run;
                sync_reasons::join(earlier_reason, reason);
            }
            read => {
                self.waiting
                    .retain(|waiting| !matches!(waiting, Action::ReadNicknames { .. }));
                self.waiting.push_back(read);
            }
        }
    }
}

fn is_role_job(action: &Action) -> bool {
    matches!(
        action,
        Action::SyncRoles { .. } | Action::ReadNicknames { .. }
    )
}
