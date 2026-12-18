use std::num::NonZeroU64;
use std::sync::Arc;

use super::http::send;
use tokio::sync::{Mutex, mpsc};
use tokio::task::JoinHandle;
use tracing::warn;
use twilight_http::Client;
use twilight_model::id::Id;
use twilight_model::id::marker::GuildMarker;

// Gives and takes the Discord roles and nicknames that follow the links.
pub struct RoleSyncer {
    client: Arc<Client>,
    servers: ServerCache,
}

impl RoleSyncer {
    pub fn new(client: Arc<Client>) -> Self {
        Self {
            client,
            servers: ServerCache::default(),
        }
    }

    // A role the bot may not give, or a member who left, only fails that one call.
    pub async fn sync(
        &self,
        channel: Option<NonZeroU64>,
        member: NonZeroU64,
        add: &[NonZeroU64],
        remove: &[NonZeroU64],
        nickname: Option<&str>,
    ) {
        let server = match self.servers.of(&self.client, channel).await {
            Ok(server) => server,
            Err(err) => {
                warn!(error = %err, "cannot find the Discord server for the role sync");
                return;
            }
        };
        let user = Id::from(member);
        for &role in add {
            let result = send(
                &self.client,
                self.client
                    .add_guild_member_role(server, user, Id::from(role)),
            )
            .await;
            if let Err(err) = result {
                warn!(error = %err, %role, "cannot give a synced role");
            }
        }
        for &role in remove {
            let result = send(
                &self.client,
                self.client
                    .remove_guild_member_role(server, user, Id::from(role)),
            )
            .await;
            if let Err(err) = result {
                warn!(error = %err, %role, "cannot take a synced role");
            }
        }
        if let Some(nickname) = nickname {
            let result = send(
                &self.client,
                self.client
                    .update_guild_member(server, user)
                    .nick(Some(nickname)),
            )
            .await;
            if let Err(err) = result {
                warn!(error = %err, "cannot set a synced nickname");
            }
        }
    }
}

pub type CallError = Box<dyn std::error::Error + Send + Sync>;

// The server of the guild channel, which calls about members need. An admin can move the
// guild channel in /config, so the cache holds the channel that it is for.
#[derive(Default)]
pub struct ServerCache(Mutex<Option<(NonZeroU64, Id<GuildMarker>)>>);

impl ServerCache {
    pub async fn of(
        &self,
        client: &Client,
        channel: Option<NonZeroU64>,
    ) -> Result<Id<GuildMarker>, CallError> {
        let channel = channel.ok_or("no guild channel is set")?;
        let mut cached = self.0.lock().await;
        if let Some((known, server)) = *cached
            && known == channel
        {
            return Ok(server);
        }
        let found = send(client, client.channel(Id::from(channel)))
            .await?
            .model()
            .await?;
        let server = found.guild_id.ok_or("the guild channel is in no server")?;
        *cached = Some((channel, server));
        Ok(server)
    }
}

pub struct RoleJob {
    pub channel: Option<NonZeroU64>,
    pub member: NonZeroU64,
    pub add: Vec<NonZeroU64>,
    pub remove: Vec<NonZeroU64>,
    pub nickname: Option<String>,
}

// Role calls run in their own task, one after another, so a full sync of a big guild never
// holds up chat and commands. A guild has at most 125 members, so the queue holds a full sync,
// and the core waits for room only when syncs pile up.
// The task ends once the sender is gone and the queue is empty, so a stop can wait for it.
pub fn spawn(client: Arc<Client>) -> (mpsc::Sender<RoleJob>, JoinHandle<()>) {
    let (jobs, mut queue) = mpsc::channel::<RoleJob>(256);
    let syncer = RoleSyncer::new(client);
    let worker = tokio::spawn(async move {
        while let Some(job) = queue.recv().await {
            syncer
                .sync(
                    job.channel,
                    job.member,
                    &job.add,
                    &job.remove,
                    job.nickname.as_deref(),
                )
                .await;
        }
    });
    (jobs, worker)
}
