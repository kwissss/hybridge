use std::num::NonZeroU64;

use twilight_model::channel::message::{AllowedMentions, MessageFlags};
use twilight_model::id::Id;

use super::http::{read_answer, send};
use super::post::{Poster, allowed_mentions, open_dm, outcome};
use crate::bridge::{Card, PostOutcome};
use crate::telemetry;

pub enum Dm {
    Sent,
    Refused,
    Failed,
}

impl Poster {
    // A member who blocks DMs from server members makes Discord refuse this, so the caller falls
    // back.
    pub async fn link_notice(&self, member: NonZeroU64, card: &Card) -> Dm {
        let (components, _) = self.draw(card, true).await;
        let sent = async {
            let channel = open_dm(&self.client, member).await?;
            // One try, because Discord may have taken a notice whose answer was lost, and another
            // try would show it twice. A notice that reached no one goes out again with the
            // member's next message, unless the bridge stops first.
            send(
                &self.client,
                self.client
                    .create_message(channel)
                    .flags(MessageFlags::IS_COMPONENTS_V2 | MessageFlags::SUPPRESS_NOTIFICATIONS)
                    .components(&components)
                    .allowed_mentions(Some(&AllowedMentions::default())),
            )
            .await
        }
        .await;
        match sent {
            Ok(()) => Dm::Sent,
            Err(err) if err.status() == Some(403) => {
                telemetry::log_error!(
                    info,
                    err,
                    "Discord refuses a DM to a member, so the notice goes to the channel"
                );
                Dm::Refused
            }
            Err(err) => {
                telemetry::warn_failed!(err, "cannot send a DM");
                Dm::Failed
            }
        }
    }

    // Only `member` gets a ping, where the card mentions them.
    pub async fn link_notice_reply(
        &self,
        member: NonZeroU64,
        channel: NonZeroU64,
        message: Option<NonZeroU64>,
        card: &Card,
    ) -> PostOutcome {
        let (components, _) = self.draw(card, true).await;
        let mentions = allowed_mentions(&[member], None);
        let mut request = self
            .client
            .create_message(Id::from(channel))
            // twilight checks the components against the flags set before them.
            .flags(MessageFlags::IS_COMPONENTS_V2)
            .components(&components)
            .allowed_mentions(Some(&mentions));
        if let Some(message) = message {
            request = request.reply(Id::from(message));
        }
        // One try, for the reason in `link_notice`.
        let sent = read_answer(&self.client, request).await;
        let sent = sent.map(|message| message.id);
        outcome(channel, sent, "cannot reply with a link notice")
    }
}
