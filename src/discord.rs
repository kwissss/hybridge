use std::num::NonZeroU64;

use tokio::sync::mpsc;
use tracing::{error, warn};
use twilight_gateway::{
    Event as GatewayEvent, EventTypeFlags, Intents, Shard, ShardId, StreamExt as _,
};
use twilight_http::Client;
use twilight_model::channel::message::AllowedMentions;
use twilight_model::id::Id;

use crate::bridge::{Event, Side};

pub async fn run_gateway(token: String, events: mpsc::UnboundedSender<Event>) {
    let mut shard = Shard::new(ShardId::ONE, token, Intents::GUILDS);
    let wanted = EventTypeFlags::READY | EventTypeFlags::RESUMED;
    while let Some(item) = shard.next_event(wanted).await {
        let event = match item {
            Ok(GatewayEvent::Ready(_) | GatewayEvent::Resumed) => Event::Connected(Side::Discord),
            Ok(GatewayEvent::GatewayClose(_)) => Event::Disconnected(Side::Discord),
            Ok(_) => continue,
            Err(err) => {
                warn!(error = %err, "Discord gateway error");
                continue;
            }
        };
        if events.send(event).is_err() {
            return;
        }
    }
    error!("the Discord gateway closed for good, check the Discord token");
    let _ = events.send(Event::Disconnected(Side::Discord));
}

pub struct Poster {
    client: Client,
}

impl Poster {
    pub fn new(token: String) -> Self {
        Self {
            client: Client::new(token),
        }
    }

    pub async fn post(&self, channel: NonZeroU64, content: &str) {
        // The default allows no pings, so "@everyone" from the game pings nobody.
        let no_pings = AllowedMentions::default();
        let result = self
            .client
            .create_message(Id::new(channel.get()))
            .content(content)
            .allowed_mentions(Some(&no_pings))
            .await;
        if let Err(err) = result {
            warn!(error = %err, "cannot post to the relay channel");
        }
    }
}
