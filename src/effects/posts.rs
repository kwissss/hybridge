use std::num::NonZeroU64;
use std::sync::Arc;

use tokio::sync::mpsc::error::TrySendError;
use tracing::Instrument;

use super::Effects;
use super::queue::{Ahead, Owed};
use crate::bridge::{Card, Event, Post, PostOutcome, PostTag, Relayed, RelayedLines, Side};
use crate::discord::post::{Poster, Sent};
use crate::heads::Head;
use crate::instruments::{Instruments, Queue};
use crate::telemetry::{self, Traced, start_action_span};

impl Effects {
    // Discord needs an interaction reply within 3 seconds, so the core loop never waits for
    // room in the post queue. On a stop, the stop's own posts go out ahead of the queue, each on a
    // task of its own, so a panic ends only its post and the rest of the stop goes on. `start` also
    // does what comes before the job's turn, such as the download of a head, because on a stop that
    // goes under the action's span too.
    pub(super) async fn queue<F>(&self, start: impl FnOnce() -> F)
    where
        F: Future<Output = ()> + Send + 'static,
    {
        if self.stopping {
            let post = async { tokio::spawn(start().in_current_span()).await };
            let _ = post.instrument(start_action_span()).await;
            return;
        }
        let job = Traced::current(start()).run(Queue::Posts);
        if let Err(TrySendError::Full(_)) = self.posts.try_send(Box::pin(job)) {
            telemetry::warn_failed!("the queue of Discord posts is full", "a post is lost");
            self.instruments.dropped(Queue::Posts);
        }
    }

    pub(super) async fn post<F>(&self, job: impl FnOnce(Arc<Poster>) -> F)
    where
        F: Future<Output = ()> + Send + 'static,
    {
        self.queue(|| job(self.poster.clone())).await
    }

    pub(super) async fn post_card(&self, channel: NonZeroU64, card: Card) {
        self.post(|poster| {
            let post = self.card_job(poster, channel, card);
            async move {
                post.await;
            }
        })
        .await;
    }

    // A card that also goes into the log, and only there without a channel. The core gets `lost`
    // with the text when the post fails, and the outcome for the tag. Discord pings the role.
    pub(super) async fn logged_card(
        &self,
        tag: Option<PostTag>,
        channel: Option<NonZeroU64>,
        card: Card,
        role: Option<NonZeroU64>,
        lost: Option<fn(String) -> Event>,
        log: impl FnOnce(&str),
    ) {
        let text = card.sections.join("\n");
        let tagged = tag.map(|tag| {
            let failed = Event::Posted { tag, message: None };
            (tag, Owed::new(self.priority.clone(), failed))
        });
        let Some(channel) = channel else {
            return start_action_span().in_scope(|| {
                log(&text);
                // Nothing was posted, so its owner acts as on a failed post.
                drop(tagged);
            });
        };
        let owed = lost.map(|lost| Owed::new(self.priority.clone(), lost(text.clone())));
        self.post(|poster| {
            log(&text);
            let head = self.head(Some(&card));
            async move {
                let outcome = poster.post_alert(channel, &card, head.await, role).await;
                if outcome != PostOutcome::Failed
                    && let Some(owed) = owed
                {
                    owed.pay(None);
                }
                if let Some((tag, owed)) = tagged {
                    owed.pay(Some(posted(tag, outcome)));
                }
            }
        })
        .await;
    }

    fn card_job(
        &self,
        poster: Arc<Poster>,
        channel: NonZeroU64,
        card: Card,
    ) -> impl Future<Output = PostOutcome> + Send + use<> {
        let head = self.head(Some(&card));
        async move { poster.post_card(channel, &card, head.await).await }
    }

    // The owner of a lost post acts as on a failed one.
    pub(super) async fn tagged_post(&self, tag: PostTag, post: Post) {
        let owed = Owed::new(self.priority.clone(), Event::Posted { tag, message: None });
        let instruments = self.instruments.clone();
        self.post(|poster| {
            let head = self.head(match &post {
                Post::Chat(chat) => card_of(&chat.lines),
                Post::Card { card, .. } | Post::Dm { card, .. } => Some(card),
            });
            async move {
                let head = head.await;
                let outcome = match post {
                    Post::Chat(chat) => {
                        let sent = poster.post_lines(&chat, head).await;
                        if sent.posted() {
                            count_relayed(&instruments, chat.relayed);
                        }
                        match sent {
                            Sent::Outcome(outcome) => outcome,
                            Sent::Refused => return owed.pay(Some(Event::WebhookRefused(tag))),
                            Sent::Full => return owed.pay(Some(Event::WebhooksFull(tag))),
                        }
                    }
                    Post::Card { channel, card } => poster.post_card(channel, &card, head).await,
                    Post::Dm { member, card } => poster.direct_message(member, &card, head).await,
                };
                owed.pay(Some(posted(tag, outcome)));
            }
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

fn posted(tag: PostTag, outcome: PostOutcome) -> Event {
    match outcome {
        PostOutcome::WithoutId => Event::PostedWithoutId(tag),
        outcome => Event::Posted {
            tag,
            message: outcome.message(),
        },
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
