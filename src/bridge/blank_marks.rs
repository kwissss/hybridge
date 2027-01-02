use std::num::NonZeroU64;
use std::time::Instant;

use super::head_emojis::put_head;
use super::head_places::with_heads;
use super::marks::Mark;
use super::posts::Owner;
use super::{Action, Card, ChatPost, Core, MessageRef, PlayerUuid, Post, RelayedLines};

// A post that went out with the blank mark for each head that was on the way, with its card as it
// was before the heads went in.
pub(super) struct BlankMarkPost {
    pub card: Card,
    // The player whose head stands at the start of the first section.
    pub start: Option<PlayerUuid>,
    // The players who have the blank mark.
    pub missing: Vec<PlayerUuid>,
    pub pings: Vec<NonZeroU64>,
}

#[derive(Default)]
pub(super) struct BlankMarks {
    // Posts with a head that is still on the way.
    posted: Vec<(MessageRef, BlankMarkPost)>,
}

impl Action {
    // The members whom a new post pings, when the post may go out with the blank mark, because
    // no feature edits it. Any other card takes only the heads that are there.
    pub(super) fn blank_mark_pings(&self) -> Option<&[NonZeroU64]> {
        match self {
            Action::PostCard { .. } => Some(&[]),
            Action::PostChat(ChatPost {
                lines: RelayedLines::Card(_),
                pings,
                ..
            })
            | Action::Post {
                post:
                    Post::Chat(ChatPost {
                        lines: RelayedLines::Card(_),
                        pings,
                        ..
                    }),
                ..
            } => Some(pings),
            _ => None,
        }
    }
}

impl Core {
    // The edit needs the message ID, so a post without a tag gets one. The only tagged post that
    // takes the blank mark is a player's line.
    pub(super) fn tagged_for_edit(&mut self, action: Action, blank: BlankMarkPost) -> Action {
        let post = match action {
            Action::PostCard { channel, card } => Post::Card { channel, card },
            Action::PostChat(post) => Post::Chat(post),
            tagged => {
                if let Action::Post { tag, .. } = tagged {
                    self.posts.blank_marked(tag, blank);
                }
                return tagged;
            }
        };
        self.posts.post(Owner::BlankMark(blank), post).1
    }

    // The uploads can answer before or after Discord names the message.
    pub(super) fn blank_mark_posted(
        &mut self,
        post: BlankMarkPost,
        message: Option<MessageRef>,
        now: Instant,
    ) -> Vec<Action> {
        let Some(message) = message else {
            return vec![];
        };
        self.head_edit(message, post, now).into_iter().collect()
    }

    pub(super) fn fill_blank_marks(&mut self, uuid: PlayerUuid, now: Instant) -> Vec<Action> {
        let (answered, waiting): (Vec<_>, Vec<_>) = std::mem::take(&mut self.blank_marks.posted)
            .into_iter()
            .partition(|(_, post)| post.missing.contains(&uuid));
        self.blank_marks.posted = waiting;
        answered
            .into_iter()
            .filter_map(|(message, post)| self.head_edit(message, post, now))
            .collect()
    }

    // One edit, once no head is on the way. A head whose upload failed keeps the blank mark, and
    // the edit takes the newest emoji of a head that was there from the start.
    fn head_edit(
        &mut self,
        message: MessageRef,
        post: BlankMarkPost,
        now: Instant,
    ) -> Option<Action> {
        let missing = &post.missing;
        if (missing.iter()).any(|uuid| self.head_emojis.on_the_way(*uuid)) {
            self.blank_marks.posted.push((message, post));
            return None;
        }
        if !(missing.iter()).any(|uuid| self.head_there(*uuid, now).is_some()) {
            return None;
        }
        let blank = self.mark(Mark::Blank);
        let mut head = |uuid| {
            let blank = || missing.contains(&uuid).then(|| blank.clone());
            self.head_there(uuid, now).or_else(blank)
        };
        let mut card = with_heads(&post.card, &mut head);
        if let Some(head) = post.start.and_then(head) {
            put_head(&mut card, &head);
        }
        Some(Action::EditMessage {
            message,
            card,
            enabled: true,
            pings: post.pings,
        })
    }
}
