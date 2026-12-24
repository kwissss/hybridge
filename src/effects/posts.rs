use std::num::NonZeroU64;
use std::sync::Arc;

use tokio::sync::mpsc::error::TrySendError;
use tracing::Instrument;

use super::Effects;
use super::queue::{Ahead, Owed};
use crate::bridge::{
    Card, ChatPost, Event, MessageRef, Post, PostTag, Relayed, RelayedLines, Side,
};
use crate::discord::post::{Poster, Sent};
use crate::heads::Head;
use crate::instruments::{Instruments, Queue};
use crate::telemetry::{self, Traced};

impl Effects {
    // Discord needs an interaction reply within 3 seconds, so the core loop never waits for
    // room in the post queue. On a stop, the stop's own posts go out ahead of the queue, each on a
    // task of its own, so a panic ends only its post and the rest of the stop goes on.
    pub(super) async fn queue(&self, job: impl Future<Output = ()> + Send + 'static) {
        if self.stopping {
            let _ = tokio::spawn(job.in_current_span()).await;
            return;
        }
        let job = Traced::current(job).run(Queue::Posts);
        if let Err(TrySendError::Full(_)) = self.posts.try_send(Box::pin(job)) {
            telemetry::warn_failed!("the queue of Discord posts is full", "a post is lost");
            self.instruments.dropped(Queue::Posts);
        }
    }

    pub(super) async fn post<F>(&self, job: impl FnOnce(Arc<Poster>) -> F)
    where
        F: Future<Output = ()> + Send + 'static,
    {
        self.queue(job(self.poster.clone())).await
    }

    pub(super) async fn post_card(&self, channel: NonZeroU64, card: Card) {
        let head = self.head(Some(&card));
        self.post(|poster| async move {
            poster.post_card(channel, &card, head.await).await;
        })
        .await;
    }

    // The owner of a lost post acts as on a failed one.
    pub(super) async fn tagged_post(&self, tag: PostTag, post: Post) {
        let owed = Owed::new(self.priority.clone(), Event::Posted { tag, message: None });
        let instruments = self.instruments.clone();
        let head = self.head(match &post {
            Post::Chat(chat) => card_of(&chat.lines),
            Post::Card { card, .. } | Post::Dm { card, .. } => Some(card),
        });
        self.post(|poster| async move {
            let head = head.await;
            let message = match post {
                Post::Chat(ChatPost {
                    channel,
                    lines,
                    relayed,
                }) => match poster.post_lines(channel, &lines, head).await {
                    Sent::Posted(message) => {
                        count_relayed(&instruments, relayed);
                        Some(MessageRef { channel, message })
                    }
                    Sent::Refused => return owed.pay(Some(Event::WebhookRefused(tag))),
                    Sent::Full => return owed.pay(Some(Event::WebhooksFull(tag))),
                    Sent::Failed => None,
                },
                Post::Card { channel, card } => poster
                    .post_card(channel, &card, head)
                    .await
                    .map(|message| MessageRef { channel, message }),
                Post::Dm { member, card } => poster.direct_message(member, &card, head).await,
            };
            owed.pay(Some(Event::Posted { tag, message }));
        })
        .await;
    }

    pub(super) fn head(&self, card: Option<&Card>) -> impl Future<Output = Head> + Send + use<> {
        let drawing = card.map(|card| Ahead::start(self.poster.head(card)));
        async move {
            match drawing {
                Some(drawing) => drawing.take().await.unwrap_or(Head::Missing),
                None => Head::Missing,
            }
        }
    }
}

// A post as the player has no head file, so only the card look draws one.
pub(super) fn card_of(lines: &RelayedLines) -> Option<&Card> {
    match lines {
        RelayedLines::Card(card) => Some(card),
        _ => None,
    }
}

pub(super) fn count_relayed(instruments: &Instruments, relayed: Vec<Relayed>) {
    for Relayed { chat, messages } in relayed {
        instruments.relayed(Side::Discord, chat, messages);
    }
}
