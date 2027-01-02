use std::collections::HashMap;
use std::num::NonZeroU64;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering::Relaxed;

use tokio::sync::Mutex;
use twilight_http::request::AuditLogReason;
use twilight_model::channel::message::MessageFlags;
use twilight_model::channel::message::component::Component;
use twilight_model::id::Id;
use twilight_model::id::marker::{ApplicationMarker, WebhookMarker};

use super::http::{CurrentClient, Error, read_answer, read_list};
use super::post::{allowed_mentions, outcome};
use super::retries::retried;
use crate::bridge::{AsPlayer, PostOutcome};
use crate::telemetry;

// Discord refuses a webhook name with "discord" in it.
const NAME: &str = "Hybridge";
// Discord's error code "Maximum number of webhooks reached", for one channel.
const WEBHOOKS_FULL: u64 = 30007;
const REASON: &str = "Posts chat as the player";
const NOT_FOUND: &str = "cannot find the webhook of a channel";

pub enum Sent {
    Outcome(PostOutcome),
    // The bot lacks Manage Webhooks in the channel.
    Refused,
    // The channel is at Discord's limit of webhooks, and none of them is the bot's.
    Full,
}

impl Sent {
    // Whether the message is up.
    pub fn posted(&self) -> bool {
        matches!(self, Self::Outcome(outcome) if *outcome != PostOutcome::Failed)
    }
}

#[derive(Clone, Copy)]
pub enum Body<'a> {
    Text(&'a str),
    Card(&'a [Component]),
}

type Webhook = (Id<WebhookMarker>, String);

// The webhook that the bot owns in each bridge channel, which posts lines as the player.
pub struct Webhooks {
    client: Arc<CurrentClient>,
    // The lock also keeps two posts from making two webhooks in one channel.
    known: Mutex<HashMap<NonZeroU64, Webhook>>,
    // Never used for posts, because the bridge reads its messages and would answer its own.
    test_webhook: Option<NonZeroU64>,
}

impl Webhooks {
    pub fn new(client: Arc<CurrentClient>, test_webhook: Option<NonZeroU64>) -> Self {
        Self {
            client,
            known: Mutex::new(HashMap::new()),
            test_webhook,
        }
    }

    pub async fn execute(
        &self,
        application: Id<ApplicationMarker>,
        channel: NonZeroU64,
        player: &AsPlayer,
        body: Body<'_>,
        pings: &[NonZeroU64],
    ) -> Sent {
        let mentions = &allowed_mentions(pings, None);
        // Someone can delete the webhook, and then the bot makes a new one.
        let deleted = &AtomicBool::new(false);
        // Whether the last try got as far as the post.
        let found = &AtomicBool::new(false);
        let posted = retried(|| async move {
            loop {
                let webhook = self.webhook(application, channel).await;
                found.store(webhook.is_ok(), Relaxed);
                let (id, token) = match webhook {
                    Ok(webhook) => webhook,
                    Err(err) => return refusal(err.status(), err.code()).map(Err).ok_or(err),
                };
                let request = (self.client.execute_webhook(id, &token))
                    .username(&player.name)
                    .avatar_url(&player.avatar)
                    .allowed_mentions(Some(mentions));
                // twilight checks the components against the flags set before them.
                let request = match body {
                    Body::Text(text) => request.content(text),
                    Body::Card(components) => request
                        .flags(MessageFlags::IS_COMPONENTS_V2)
                        .components(components),
                };
                match read_answer(&self.client, request.wait()).await {
                    Err(err) if err.status() == Some(404) && !deleted.swap(true, Relaxed) => {
                        self.known.lock().await.remove(&channel);
                    }
                    result => return result.map(|message| Ok(message.id)),
                }
            }
        })
        .await;
        let posted = match posted {
            Ok(Err(sent)) => return sent,
            Ok(Ok(message)) => Ok(message),
            // No message is up, also when only the answer about the webhook cannot be read.
            Err(err) if !found.load(Relaxed) => {
                telemetry::warn_failed!(err, "{NOT_FOUND}");
                return Sent::Outcome(PostOutcome::Failed);
            }
            Err(err) => Err(err),
        };
        let failed = "cannot post to Discord as the player";
        Sent::Outcome(outcome(channel, posted, failed))
    }

    // A refusal or a failure leaves the lookup to the first post.
    pub async fn prepare(&self, application: Id<ApplicationMarker>, channel: NonZeroU64) {
        if let Err(err) = self.webhook(application, channel).await
            && refusal(err.status(), err.code()).is_none()
        {
            telemetry::warn_failed!(err, "{NOT_FOUND}");
        }
    }

    async fn webhook(
        &self,
        application: Id<ApplicationMarker>,
        channel: NonZeroU64,
    ) -> Result<Webhook, Error> {
        let mut known = self.known.lock().await;
        if let Some(webhook) = known.get(&channel) {
            return Ok(webhook.clone());
        }
        let webhook = self.find_or_create(application, channel).await?;
        known.insert(channel, webhook.clone());
        Ok(webhook)
    }

    async fn find_or_create(
        &self,
        application: Id<ApplicationMarker>,
        channel: NonZeroU64,
    ) -> Result<Webhook, Error> {
        let channel = Id::from(channel);
        let listed = read_list(&self.client, self.client.channel_webhooks(channel)).await?;
        let owned = (listed.into_iter())
            .filter(|webhook| {
                webhook.application_id == Some(application)
                    && Some(webhook.id.into_nonzero()) != self.test_webhook
            })
            .find_map(|webhook| Some((webhook.id, webhook.token?)));
        if let Some(webhook) = owned {
            return Ok(webhook);
        }
        let create = self.client.create_webhook(channel, NAME).reason(REASON);
        let created = read_answer(&self.client, create).await?;
        let token = created.token.ok_or("the new webhook has no token")?;
        Ok((created.id, token))
    }
}

// What a failed lookup of the webhook says about the channel, from the status and Discord's code.
// None is any other failure, which `retried` tries again when it can pass.
pub(super) fn refusal(status: Option<u16>, code: Option<u64>) -> Option<Sent> {
    if status == Some(403) {
        Some(Sent::Refused)
    } else if code == Some(WEBHOOKS_FULL) {
        Some(Sent::Full)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use twilight_http::error::ErrorType;
    use twilight_http::response::StatusCode;

    use super::Sent;
    use crate::discord::http::{code, status};
    use crate::discord::retries::{failure, wait_after};

    fn refusal(kind: &ErrorType) -> Option<Sent> {
        super::refusal(status(kind), code(kind))
    }

    fn answered(status: StatusCode, code: u64) -> ErrorType {
        let body = format!(r#"{{"code":{code},"message":"an error"}}"#);
        ErrorType::Response {
            error: serde_json::from_str(&body).expect("the body is an error of Discord"),
            body: body.into(),
            status,
        }
    }

    #[test]
    fn a_failed_lookup_that_passes_is_tried_again() {
        let lost = io::Error::from(io::ErrorKind::ConnectionReset);
        let cases = [
            (
                "a server error",
                answered(StatusCode::GATEWAY_UNAVAILABLE, 0),
                None,
            ),
            (
                "a lost connection",
                ErrorType::RequestError,
                Some(&lost as &(dyn std::error::Error + 'static)),
            ),
            ("a timeout", ErrorType::RequestTimedOut, None),
        ];
        for (name, kind, source) in cases {
            assert!(refusal(&kind).is_none(), "{name}");
            assert!(wait_after(&[failure(&kind, source)]).is_some(), "{name}");
        }
    }

    #[test]
    fn a_refused_lookup_is_not_tried_again() {
        // Discord's codes "Missing Permissions" and "Maximum number of webhooks reached".
        let forbidden = answered(StatusCode::FORBIDDEN, 50013);
        assert!(matches!(refusal(&forbidden), Some(Sent::Refused)));
        let full = answered(StatusCode::BAD_REQUEST, 30007);
        assert!(matches!(refusal(&full), Some(Sent::Full)));
    }
}
