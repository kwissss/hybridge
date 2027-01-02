use std::num::NonZeroU64;

use super::posts::Posts;
use super::{Action, Card, MessageRef, PostTag};

// A post that its feature edits later. Discord names the message only after the post, so a card
// that comes before the name waits here.
pub(super) enum EditablePost {
    OnItsWay {
        tag: PostTag,
        // The newest card that came too early.
        early: Option<Box<Card>>,
    },
    Named {
        // None for a post from the store.
        tag: Option<PostTag>,
        message: MessageRef,
    },
}

impl EditablePost {
    pub(super) fn new(tag: PostTag) -> Self {
        Self::OnItsWay { tag, early: None }
    }

    pub(super) fn from_store(message: MessageRef) -> Self {
        Self::Named { tag: None, message }
    }

    // Gives the edit that shows the early card, if one waits.
    pub(super) fn named(&mut self, message: MessageRef) -> Option<Action> {
        let Self::OnItsWay { tag, early } = self else {
            return None;
        };
        let early = early.take();
        *self = Self::Named {
            tag: Some(*tag),
            message,
        };
        early.map(|card| edit(message, *card, true))
    }

    // Gives nothing until Discord names the message.
    pub(super) fn edit(&mut self, card: Card) -> Option<Action> {
        match self {
            Self::OnItsWay { early, .. } => {
                *early = Some(Box::new(card));
                None
            }
            Self::Named { message, .. } => Some(edit(*message, card, true)),
        }
    }

    // The last card, with its buttons off. Before the name, `Posts` keeps it and edits it in then.
    pub(super) fn end(self, card: Card, posts: &mut Posts) -> Option<Action> {
        match self {
            Self::OnItsWay { tag, .. } => {
                posts.ended(tag, card);
                None
            }
            Self::Named { message, .. } => Some(edit(message, card, false)),
        }
    }

    pub(super) fn message(&self) -> Option<MessageRef> {
        match self {
            Self::OnItsWay { .. } => None,
            Self::Named { message, .. } => Some(*message),
        }
    }

    // None for a post from the store.
    pub(super) fn tag(&self) -> Option<PostTag> {
        match self {
            Self::OnItsWay { tag, .. } => Some(*tag),
            Self::Named { tag, .. } => *tag,
        }
    }

    pub(super) fn has_tag(&self, tag: PostTag) -> bool {
        self.tag() == Some(tag)
    }

    pub(super) fn is_one_of(&self, messages: &[NonZeroU64]) -> bool {
        self.message()
            .is_some_and(|message| messages.contains(&message.message))
    }
}

fn edit(message: MessageRef, card: Card, enabled: bool) -> Action {
    Action::EditMessage {
        message,
        card,
        enabled,
        pings: Vec::new(),
    }
}
