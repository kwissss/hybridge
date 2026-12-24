use super::discord_access::ChannelPermission::{AddReactions, AttachFiles, ReadMessageHistory};
use super::{Action, CardHead, Core};

impl Core {
    // Every action passes here before it leaves the core, so no feature sends a request in a
    // channel that Discord refuses there. Discord bans a bot for a while after too many refused
    // requests. A reaction and a reply need Read Message History, and a new emoji on a message
    // needs Add Reactions too. Without them, the bot has no reaction to take back. A card's large
    // head goes as a file, which needs Attach Files. Discord names no permission for an edit of
    // the bot's own message, so an edit needs what a post needs.
    pub(super) fn within_access(&self, actions: Vec<Action>) -> Vec<Action> {
        let access = self.access();
        actions
            .into_iter()
            .filter_map(|mut action| match action {
                Action::AddReaction { channel, .. } | Action::RemoveReaction { channel, .. }
                    if !access.has_in(channel, AddReactions)
                        || !access.has_in(channel, ReadMessageHistory) =>
                {
                    None
                }
                Action::EditMessage { message, .. } if !access.can_edit_in(message.channel) => None,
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
                _ => Some(action),
            })
            .map(|mut action| {
                let files = action
                    .card_channel()
                    .is_none_or(|channel| access.has_in(channel, AttachFiles));
                if let Some(card) = action.card_mut().filter(|_| !files)
                    && matches!(card.head, Some(CardHead::Thumbnail(_)))
                {
                    card.head = None;
                }
                action
            })
            .collect()
    }
}
