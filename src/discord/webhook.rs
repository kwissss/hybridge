use std::collections::HashMap;
use std::num::NonZeroU64;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering::Relaxed;

use tokio::sync::Mutex;
use twilight_http::Client;
use twilight_http::request::AuditLogReason;
use twilight_model::channel::message::MessageFlags;
use twilight_model::channel::message::component::Component;
use twilight_model::id::Id;
use twilight_model::id::marker::{ApplicationMarker, WebhookMarker};

use super::http::{Error, read_answer, read_list};
use super::post::{allowed_mentions, outcome};
use super::retries::retried;
use crate::bridge::{AsPlayer, PostOutcome};
use crate::telemetry;

// Discord refuses a webhook name with "discord" in it.
const NAME: &str = "Hybridge";
// Discord's error code "Maximum number of webhooks reached", for one channel.
const WEBHOOKS_FULL: u64 = 30007;
const REASON: &str = "Posts chat as the player";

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
    client: Arc<Client>,
    // The lock also keeps two posts from making two webhooks in one channel.
    known: Mutex<HashMap<NonZeroU64, Webhook>>,
    // Never used for posts, because the bridge reads its messages and would answer its own.
    test_webhook: Option<NonZeroU64>,
}

impl Webhooks {
    pub fn new(client: Arc<Client>, test_webhook: Option<NonZeroU64>) -> Self {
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
        let mentions = &allowed_mentions(pings);
        // Someone can delete the webhook, and then the bot makes a new one.
        let deleted = &AtomicBool::new(false);
        let posted = retried(|| async move {
            loop {
                let (id, token) = match self.webhook(application, channel).await {
                    Ok(webhook) => webhook,
                    Err(sent) => return Ok(Err(sent)),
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
            Err(err) => Err(err),
        };
        let failed = "cannot post to Discord as the player";
        Sent::Outcome(outcome(channel, posted, failed))
    }

    // A refusal or a failure leaves the lookup to the first post.
    pub async fn prepare(&self, application: Id<ApplicationMarker>, channel: NonZeroU64) {
        let _ = self.webhook(application, channel).await;
    }

    async fn webhook(
        &self,
        application: Id<ApplicationMarker>,
        channel: NonZeroU64,
    ) -> Result<Webhook, Sent> {
        let mut known = self.known.lock().await;
        if let Some(webhook) = known.get(&channel) {
            return Ok(webhook.clone());
        }
        let webhook = self
            .find_or_create(application, channel)
            .await
            .map_err(|err| {
                if err.status() == Some(403) {
                    Sent::Refused
                } else if err.code() == Some(WEBHOOKS_FULL) {
                    Sent::Full
                } else {
                    telemetry::warn_failed!(err, "cannot find the webhook of a channel");
                    Sent::Outcome(PostOutcome::Failed)
                }
            })?;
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
