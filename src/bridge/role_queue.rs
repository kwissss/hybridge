use std::collections::{HashMap, VecDeque};
use std::num::NonZeroU64;

use super::disabled::Feature;
use super::{Action, Core, PlayerUuid, sync_reasons};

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
    // The player of the removed link of each member whose roles leave after an unlink, while the
    // member's sync waits here.
    pub(super) unlinked: HashMap<NonZeroU64, PlayerUuid>,
}

impl Core {
    pub(super) fn role_job_done(&mut self) {
        self.role_queue.queued = self.role_queue.queued.saturating_sub(1);
    }

    // Without Manage Roles, the removals of a waiting sync wait for it, as new ones do. Once the
    // bot has it, a linked member syncs again, which takes the managed roles, so only the other
    // roles wait, such as the join roles of a member who left the guild.
    pub(super) fn keep_removals(&mut self, job: &Action) -> bool {
        let Action::SyncRoles { member, remove, .. } = job else {
            return false;
        };
        if self.can_run(Feature::RoleSync) {
            return false;
        }
        let linked = self.links.of_discord(*member).is_some();
        // An unlink after the loss already keeps the member's managed roles.
        let kept: Vec<NonZeroU64> = (self.role_sync.waiting.members.iter())
            .filter(|(waiting, ..)| waiting == member)
            .flat_map(|(_, roles, _)| roles.iter().copied())
            .collect();
        let roles: Vec<NonZeroU64> = (remove.iter().copied())
            .filter(|role| !kept.contains(role))
            .filter(|&role| {
                !linked || !self.settings.managed_roles().any(|managed| managed == role)
            })
            .collect();
        if roles.is_empty() {
            return false;
        }
        let unlinked = self.role_queue.unlinked.get(member).copied();
        let waiting = &mut self.role_sync.waiting.members;
        waiting.push((*member, roles, unlinked));
        true
    }

    // A join role counts as given once its sync is made, and it is given only once. So one that
    // the bot can no longer give stops counting, and the next sync that can give it does.
    pub(super) fn forget_lost_join_roles(&mut self, job: &Action) -> bool {
        let Action::SyncRoles { member, add, .. } = job else {
            return false;
        };
        let Some(uuid) = self.links.of_discord(*member).map(|link| link.uuid) else {
            return false;
        };
        let (roles, reach) = (self.can_run(Feature::RoleSync), self.bot_reach());
        let lost: Vec<NonZeroU64> = (add.iter().copied())
            .filter(|&role| !roles || !reach.can_change(role))
            .collect();
        let given = &mut self.role_sync.given;
        let before = given.len();
        given.retain(|(owner, role)| *owner != uuid || !lost.contains(role));
        given.len() != before
    }
}

impl RoleQueue {
    // A role job keeps its place among the actions while the queue has room and no job waits
    // before it. The other role jobs wait.
    pub(super) fn admit(&mut self, actions: Vec<Action>) -> Vec<Action> {
        let mut out = Vec::with_capacity(actions.len());
        for action in actions {
            if !is_role_job(&action) {
                out.push(action);
            } else if self.waiting.is_empty() && self.queued < ROLE_QUEUE {
                self.queued += 1;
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
        (self.queued < ROLE_QUEUE)
            .then(|| self.waiting.pop_front())
            .flatten()
    }

    pub(super) fn job_sent(&mut self) {
        self.queued += 1;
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
