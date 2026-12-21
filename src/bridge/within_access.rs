use super::discord_access::ChannelPermission::{AddReactions, ReadMessageHistory};
use super::{Action, Core};

impl Core {
    // Every action passes here before it leaves the core, so no feature sends a request in a
    // channel that Discord refuses there. Discord bans a bot for a while after too many refused
    // requests. A reaction and a reply need Read Message History, and a new emoji on a message
    // needs Add Reactions too. A reply that the bot may not make goes as a post.
    pub(super) fn within_access(&self, actions: Vec<Action>) -> Vec<Action> {
        let access = self.access();
        actions
            .into_iter()
            .filter_map(|mut action| match action {
                Action::AddReaction { channel, .. }
                    if !access.has_in(channel, AddReactions)
                        || !access.has_in(channel, ReadMessageHistory) =>
                {
                    None
                }
                Action::Reply { channel, card, .. }
                    if !access.has_in(channel, ReadMessageHistory) =>
                {
                    Some(Action::PostCard { channel, card })
                }
                Action::LinkNotice {
                    channel,
                    ref mut message,
                    ..
                } if !access.has_in(channel, ReadMessageHistory) => {
                    *message = None;
                    Some(action)
                }
                action => Some(action),
            })
            .collect()
    }
}
