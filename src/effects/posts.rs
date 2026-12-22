use std::num::NonZeroU64;
use std::sync::Arc;

use tokio::sync::mpsc::error::TrySendError;
use tracing::Instrument;

use super::Effects;
use super::queue::Ahead;
use crate::bridge::{Card, RelayedLines};
use crate::discord::post::Poster;
use crate::heads::Head;
use crate::instruments::Queue;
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
