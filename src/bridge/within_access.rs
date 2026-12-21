use std::num::NonZeroU64;

use super::discord_access::ChannelPermission::{AddReactions, AttachFiles, ReadMessageHistory};
use super::head_emojis::{Place, card_of, place_of};
use super::{Action, CardHead, Core};

impl Core {
    // Every action passes here before it leaves the core, so no feature sends a request in a
    // channel that Discord refuses there. Discord bans a bot for a while after too many refused
    // requests. A reaction and a reply need Read Message History, and a new emoji on a message
    // needs Add Reactions too. A reply that the bot may not make goes as a post. A card's large
    // head goes as a file, which needs Attach Files.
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
                _ => Some(action),
            })
            .map(|mut action| {
                let files =
                    channel_of(&action).is_none_or(|channel| access.has_in(channel, AttachFiles));
                if let Some(card) = card_of(&mut action).filter(|_| !files)
                    && matches!(card.head, Some(CardHead::Thumbnail(_)))
                {
                    card.head = None;
                }
                action
            })
            .collect()
    }
}

// The channel that a card goes to. A DM is no channel of the server.
fn channel_of(action: &Action) -> Option<NonZeroU64> {
    match action {
        Action::EditMessage { message, .. } => Some(message.channel),
        action => match place_of(action)? {
            Place::Channel(channel) => Some(channel),
            Place::Dm(_) => None,
        },
    }
}
