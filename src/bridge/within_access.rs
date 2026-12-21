use super::discord_access::ChannelPermission::{AddReactions, ReadMessageHistory};
use super::{Action, Core};

impl Core {
    // Every action passes here before it leaves the core, so no feature sends a request in a
    // channel that Discord refuses there. Discord bans a bot for a while after too many refused
    // requests. A reaction needs Read Message History, and a new emoji on a message needs Add
    // Reactions too.
    pub(super) fn within_access(&self, actions: Vec<Action>) -> Vec<Action> {
        let access = self.access();
        actions
            .into_iter()
            .filter(|action| match action {
                Action::AddReaction { channel, .. } => {
                    access.has_in(*channel, AddReactions)
                        && access.has_in(*channel, ReadMessageHistory)
                }
                _ => true,
            })
            .collect()
    }
}
