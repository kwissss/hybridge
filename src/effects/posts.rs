use std::num::NonZeroU64;
use std::sync::Arc;

use tokio::sync::mpsc::error::TrySendError;
use tracing::Instrument;

use super::Effects;
use super::queue::{Ahead, Owed};
use crate::bridge::{
    ButtonKind, Card, Event, Post, PostOutcome, PostTag, Relayed, RelayedLines, Side,
};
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
        lost: Option<Event>,
        log: impl FnOnce(&str),
    ) {
        let mut text = card.sections.join("\n");
        for link in (card.buttons.iter()).filter(|button| button.kind == ButtonKind::Link) {
            text.push_str(&format!("\n{}", link.id));
        }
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
        let owed = lost.map(|lost| Owed::new(self.priority.clone(), lost));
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

#[cfg(test)]
mod tests {
    use std::io::{Read, pipe};
    use std::num::NonZeroU64;

    use serde_json::Value;

    use crate::bridge::{Action, AlertKind, Button, ButtonKind, Card};
    use crate::effects::apply::tests::effects;
    use crate::telemetry::test_spans::logging_to;

    // The target of the one line that this alert logs, and its field with the text.
    async fn logged(channel: Option<NonZeroU64>, kind: AlertKind, card: Card) -> [String; 2] {
        let (mut read, stdout) = pipe().expect("a pipe opens");
        let guard = logging_to(stdout);
        let (effects, _queues) = effects();
        let alert = Action::Alert {
            tag: None,
            channel,
            failed_try: None,
            card,
            kind,
            role: None,
        };
        effects.apply(alert, None).await;
        // Its end closes the pipe, so the read ends.
        drop(guard);
        let mut line = String::new();
        read.read_to_string(&mut line).expect("the line is text");
        let line: Value = serde_json::from_str(&line).expect("one line of JSON");
        let text = |value: &Value| value.as_str().expect("text").to_string();
        [text(&line["target"]), text(&line["fields"]["alert"])]
    }

    #[tokio::test]
    async fn the_log_line_of_an_alert_has_the_address_of_its_link_button() {
        let address = "https://github.com/kwissss/hybridge/releases/tag/0.4.0";
        let sections = || vec!["**New release**".into(), "**New version** · 0.4.0".into()];
        let button = |id: &str, label, kind| Button {
            id: id.into(),
            label,
            kind,
            emoji: None,
            disabled: false,
        };
        let buttons = [
            button(address, "See what's new", ButtonKind::Link),
            button("guild-confirm:MyGuild", "Confirm guild", ButtonKind::Red),
        ];
        for channel in [None, Some(NonZeroU64::MIN)] {
            let card = Card::new(0, None, sections(), buttons.to_vec());
            let [target, text] = logged(channel, AlertKind::NewRelease, card).await;
            assert_eq!(target, "hybridge::effects::run");
            assert_eq!(
                text,
                format!("**New release**\n**New version** · 0.4.0\n{address}")
            );
        }
    }

    #[tokio::test]
    async fn the_login_link_goes_to_the_log_target_for_login_codes() {
        let link = "https://www.microsoft.com/link?otc=ABCD1234";
        let card = Card::new(0, None, vec![format!("**Link** · {link}")], Vec::new());
        let logged = logged(None, AlertKind::LoginPrompt, card).await;
        assert_eq!(
            logged,
            ["hybridge::login_code".into(), format!("**Link** · {link}")]
        );
    }
}
