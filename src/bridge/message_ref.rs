use std::num::NonZeroU64;

use super::{Action, Card, ReactionEmoji};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MessageRef {
    pub channel: NonZeroU64,
    pub message: NonZeroU64,
}

// What came of a post whose message ID the core needs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PostOutcome {
    Message(MessageRef),
    // Discord took the post, but its answer cannot be read. The message is up, and nothing tells its
    // ID.
    WithoutId,
    Failed,
}

impl PostOutcome {
    pub fn message(self) -> Option<MessageRef> {
        match self {
            Self::Message(message) => Some(message),
            Self::WithoutId | Self::Failed => None,
        }
    }
}

impl MessageRef {
    pub(super) fn reply(self, card: Card) -> Action {
        Action::Reply {
            channel: self.channel,
            message: self.message,
            card,
        }
    }

    pub(super) fn react(self, emoji: ReactionEmoji) -> Action {
        Action::AddReaction {
            channel: self.channel,
            message: self.message,
            emoji,
        }
    }

    pub(super) fn take_back(self, emoji: ReactionEmoji) -> Action {
        Action::RemoveReaction {
            channel: self.channel,
            message: self.message,
            emoji,
        }
    }
}
