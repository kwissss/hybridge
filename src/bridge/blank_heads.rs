use std::time::Instant;

use super::head_emojis::{HeadWait, put_head};
use super::head_names::emoji_name;
use super::marks::Mark;
use super::posts::Owner;
use super::{Action, Card, ChatPost, Core, MessageRef, PlayerUuid, Post, RelayedLines};

// A post that went out with the blank mark in its head's place, with its card as it was
// before the mark went in.
pub(super) struct BlankPost {
    uuid: PlayerUuid,
    card: Card,
}

#[derive(Default)]
pub(super) struct BlankHeads {
    // Posts whose head is still uploading.
    posted: Vec<(MessageRef, BlankPost)>,
}

impl Core {
    // A card post to a channel whose head is uploading goes out at once with the blank mark, so
    // the posts behind it do not wait. Without the blank mark, the post waits for its head.
    pub(super) fn blank_head_for(
        &self,
        action: &Action,
        waits: Option<HeadWait>,
    ) -> Option<PlayerUuid> {
        let Some(HeadWait::Emoji(uuid)) = waits else {
            return None;
        };
        let card_post = matches!(
            action,
            Action::PostCard { .. }
                | Action::PostChat(ChatPost {
                    lines: RelayedLines::Card(_),
                    ..
                })
        );
        (card_post && !self.mark(Mark::Blank).is_empty()).then_some(uuid)
    }

    // The edit needs the message ID, so the post becomes a tagged post.
    pub(super) fn post_blank(&mut self, action: Action, uuid: PlayerUuid) -> Action {
        let blank = self.mark(Mark::Blank);
        let blanked = |mut card: Card| {
            let before = card.clone();
            put_head(&mut card, &blank);
            (card, before)
        };
        let (post, card) = match action {
            Action::PostCard { channel, card } => {
                let (card, before) = blanked(card);
                (Post::Card { channel, card }, before)
            }
            Action::PostChat(ChatPost {
                channel,
                lines: RelayedLines::Card(card),
                relayed,
            }) => {
                let (card, before) = blanked(card);
                let lines = RelayedLines::Card(card);
                let post = ChatPost {
                    channel,
                    lines,
                    relayed,
                };
                (Post::Chat(post), before)
            }
            other => return other,
        };
        let owner = Owner::BlankHead(BlankPost { uuid, card });
        self.posts.post(owner, post).1
    }

    // The upload can answer before or after Discord names the message.
    pub(super) fn blank_head_posted(
        &mut self,
        post: BlankPost,
        message: Option<MessageRef>,
        now: Instant,
    ) -> Vec<Action> {
        let Some(message) = message else {
            return vec![];
        };
        if self.head_uploading(post.uuid) {
            self.blank_heads.posted.push((message, post));
            return vec![];
        }
        self.head_edit(message, post, now).into_iter().collect()
    }

    // After a failed upload, the posts keep the blank mark.
    pub(super) fn blank_heads_uploaded(&mut self, uuid: PlayerUuid, now: Instant) -> Vec<Action> {
        let (done, waiting): (Vec<_>, Vec<_>) = std::mem::take(&mut self.blank_heads.posted)
            .into_iter()
            .partition(|(_, post)| post.uuid == uuid);
        self.blank_heads.posted = waiting;
        done.into_iter()
            .filter_map(|(message, post)| self.head_edit(message, post, now))
            .collect()
    }

    fn head_edit(
        &mut self,
        message: MessageRef,
        mut post: BlankPost,
        now: Instant,
    ) -> Option<Action> {
        let head = self.shown_head(post.uuid, now)?;
        put_head(&mut post.card, &head);
        Some(Action::EditMessage {
            message,
            card: post.card,
            enabled: true,
        })
    }

    fn head_uploading(&self, uuid: PlayerUuid) -> bool {
        (self.head_emojis.listed.as_ref()).is_some_and(|listed| listed.uploading.contains(&uuid))
    }

    // The head emoji that a card can show now, if the player has one.
    fn shown_head(&mut self, uuid: PlayerUuid, now: Instant) -> Option<String> {
        let listed = self.head_emojis.listed.as_mut()?;
        if listed.uploading.contains(&uuid) || listed.making_room.values().any(|room| *room == uuid)
        {
            return None;
        }
        let emoji = listed.heads.get_mut(&uuid)?;
        emoji.used = Some(now);
        Some(format!(
            "<:{}:{}>",
            emoji_name(uuid, emoji.second_name),
            emoji.id
        ))
    }
}
