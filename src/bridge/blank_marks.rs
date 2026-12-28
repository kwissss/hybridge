use std::num::NonZeroU64;
use std::time::Instant;

use super::head_emojis::{Ready, put_head};
use super::held_posts::HeadWait;
use super::marks::Mark;
use super::posts::Owner;
use super::{Action, Card, ChatPost, Core, MessageRef, PlayerUuid, Post, RelayedLines};

// A post that went out with the blank mark in its head's place, with its card as it was
// before the mark went in.
pub(super) struct BlankMarkPost {
    uuid: PlayerUuid,
    card: Card,
    pings: Vec<NonZeroU64>,
}

// What became of a card post whose head is uploading.
pub(super) enum BlankMarked {
    // The post that goes out at once with the blank mark.
    Posted(Action),
    // The action as it came, which waits for its head.
    Waits(Action),
}

#[derive(Default)]
pub(super) struct BlankMarks {
    // Posts whose head is still uploading.
    posted: Vec<(MessageRef, BlankMarkPost)>,
}

impl Core {
    // A card post to a channel whose head is uploading goes out at once with the blank mark, so
    // the posts behind it do not wait. Without the blank mark, the post waits for its head. The
    // edit needs the message ID, so a post without a tag gets one. The only tagged post whose
    // card waits for an uploading head is a player's line.
    pub(super) fn post_with_blank_mark(
        &mut self,
        action: Action,
        waits: Option<HeadWait>,
    ) -> BlankMarked {
        let blank = self.mark(Mark::Blank);
        let (Some(HeadWait::Emoji(uuid)), false) = (waits, blank.is_empty()) else {
            return BlankMarked::Waits(action);
        };
        let blanked = |mut card: Card| {
            let before = card.clone();
            put_head(&mut card, &blank);
            (card, before)
        };
        let (post, card, pings) = match action {
            Action::PostCard { channel, card } => {
                let (card, before) = blanked(card);
                (Post::Card { channel, card }, before, Vec::new())
            }
            Action::Post {
                tag,
                post:
                    Post::Chat(ChatPost {
                        channel,
                        lines: RelayedLines::Card(card),
                        pings,
                        relayed,
                    }),
            } => {
                let (card, before) = blanked(card);
                self.posts.blank_marked(
                    tag,
                    BlankMarkPost {
                        uuid,
                        card: before,
                        pings: pings.clone(),
                    },
                );
                let post = Post::Chat(ChatPost {
                    channel,
                    lines: RelayedLines::Card(card),
                    pings,
                    relayed,
                });
                return BlankMarked::Posted(Action::Post { tag, post });
            }
            Action::PostChat(ChatPost {
                channel,
                lines: RelayedLines::Card(card),
                pings,
                relayed,
            }) => {
                let (card, before) = blanked(card);
                let lines = RelayedLines::Card(card);
                let post = ChatPost {
                    channel,
                    lines,
                    pings: pings.clone(),
                    relayed,
                };
                (Post::Chat(post), before, pings)
            }
            other => return BlankMarked::Waits(other),
        };
        let owner = Owner::BlankMark(BlankMarkPost { uuid, card, pings });
        BlankMarked::Posted(self.posts.post(owner, post).1)
    }

    // The upload can answer before or after Discord names the message.
    pub(super) fn blank_mark_posted(
        &mut self,
        post: BlankMarkPost,
        message: Option<MessageRef>,
        now: Instant,
    ) -> Vec<Action> {
        let Some(message) = message else {
            return vec![];
        };
        self.head_edit(message, post, now)
    }

    pub(super) fn fill_blank_marks(&mut self, uuid: PlayerUuid, now: Instant) -> Vec<Action> {
        let (done, waiting): (Vec<_>, Vec<_>) = std::mem::take(&mut self.blank_marks.posted)
            .into_iter()
            .partition(|(_, post)| post.uuid == uuid);
        self.blank_marks.posted = waiting;
        done.into_iter()
            .flat_map(|(message, post)| self.head_edit(message, post, now))
            .collect()
    }

    // After a failed upload, the post keeps the blank mark.
    fn head_edit(
        &mut self,
        message: MessageRef,
        mut post: BlankMarkPost,
        now: Instant,
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        match self.head_emoji(post.uuid, now, &mut actions) {
            Ready::Head(head) => {
                put_head(&mut post.card, &head);
                actions.push(Action::EditMessage {
                    message,
                    card: post.card,
                    enabled: true,
                    pings: post.pings,
                });
            }
            Ready::Waiting => self.blank_marks.posted.push((message, post)),
            Ready::Without => {}
        }
        actions
    }
}
