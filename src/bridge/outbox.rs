use std::time::Instant;

use super::{Action, Core, Interaction, routes};

impl Core {
    // The one way out of the core: it takes the actions of an event and gives back the ones that
    // leave now. Each step keeps its rule in its own module, and only this module runs a step.
    pub(super) fn finish_actions(
        &mut self,
        actions: Vec<Action>,
        pressed: Option<Interaction>,
        stopping: bool,
        now: Instant,
    ) -> Vec<Action> {
        // First, because a job for a server that the bot left would take a place in the queue.
        let actions = self.without_left_server(actions, now);
        // Before the role sync queue, because only an answer of the role worker frees a place
        // there, so a job that takes a place and does not go would hold it until a restart.
        let actions = self.within_reach(actions);
        let mut actions = self.role_queue.admit(actions);
        actions.extend(self.released_role_jobs());
        // After the role sync queue, because the guild channel can change while a job waits.
        // Before the held posts, because an alert or an audit entry that waits for a head needs
        // its channel to keep its order there, and an audit entry shows the time of its event.
        self.address(&mut actions, now);
        // Before the held posts, because a post that waits still comes after the group.
        self.end_groups_before_posts(&actions);
        let actions = self.hold_posts(actions, stopping, now);
        // After the held posts, because the bot's access can change while a post waits.
        let actions = self.within_access(actions);
        // Again, because the bot can be removed while a post waits.
        let mut actions = self.without_left_server(actions, now);
        // Last, so it reads the answers that leave.
        routes::answer_unanswered(&mut actions, pressed);
        actions
    }

    // The jobs that waited go out after the event's actions. The bot's role and permissions can
    // change while a job waits, so it passes `within_reach` again, and a job that does not go
    // takes no place in the queue.
    fn released_role_jobs(&mut self) -> Vec<Action> {
        let mut released = Vec::new();
        let (mut kept, mut forgot) = (false, false);
        while let Some(job) = self.role_queue.next_waiting() {
            kept |= self.keep_removals(&job);
            forgot |= self.forget_lost_join_roles(&job);
            if self.server_left() {
                continue;
            }
            if let Some(job) = self.within_reach(vec![job]).pop() {
                self.role_queue.job_sent();
                released.push(job);
            }
        }
        if kept {
            released.push(self.save_waiting_removals());
        }
        if forgot {
            released.push(self.save_given_join_roles());
        }
        self.role_queue.forget_sent_unlinks();
        released
    }

    // The core knows the channels, so it addresses what the adapter posts for it, and it
    // stamps the time on the footer of each audit entry.
    fn address(&self, actions: &mut [Action], now: Instant) {
        for action in actions {
            match action {
                Action::Alert { channel, .. } => {
                    *channel = self.access().log_channel();
                }
                // The entry of a move already names the old server's log channel.
                Action::Audit { channel, card } => {
                    if channel.is_none() {
                        *channel = self.access().log_channel();
                    }
                    card.stamp(self.wall_time(now));
                }
                Action::SyncRoles { channel, .. }
                | Action::ReadNicknames { channel, .. }
                | Action::ReadServerMembers { channel }
                | Action::FindMember { channel, .. } => {
                    // Discord refuses to show a deleted channel, so the adapter gets none.
                    let guild = self.settings.guild_channel();
                    *channel = guild.filter(|&guild| !self.access().deleted(guild));
                }
                _ => {}
            }
        }
    }
}
