use std::num::NonZeroU64;

use tokio::sync::{OnceCell, mpsc};
use tokio::task::JoinHandle;
use tracing::warn;
use twilight_http::Client;
use twilight_model::id::Id;
use twilight_model::id::marker::GuildMarker;

// Gives and takes the Discord roles and nicknames that follow the links.
pub struct RoleSyncer {
    client: Client,
    // The server of the guild bridge channel, which the role calls need.
    channel: Option<NonZeroU64>,
    server: OnceCell<Id<GuildMarker>>,
}

impl RoleSyncer {
    pub fn new(token: String, channel: Option<NonZeroU64>) -> Self {
        Self {
            client: Client::new(token),
            channel,
            server: OnceCell::new(),
        }
    }

    // A role the bot may not give, or a member who left, only fails that one call.
    pub async fn sync(
        &self,
        member: NonZeroU64,
        add: &[NonZeroU64],
        remove: &[NonZeroU64],
        nickname: Option<&str>,
    ) {
        let server = self
            .server
            .get_or_try_init(|| async {
                let channel = self.channel.ok_or("no guild bridge channel is set")?;
                let channel = self
                    .client
                    .channel(Id::from(channel))
                    .await?
                    .model()
                    .await?;
                let server = channel
                    .guild_id
                    .ok_or("the guild bridge channel is in no server")?;
                Ok::<_, Box<dyn std::error::Error + Send + Sync>>(server)
            })
            .await;
        let server = match server {
            Ok(server) => *server,
            Err(err) => {
                warn!(error = %err, "cannot find the Discord server for the role sync");
                return;
            }
        };
        let user = Id::from(member);
        for &role in add {
            let result = self
                .client
                .add_guild_member_role(server, user, Id::from(role))
                .await;
            if let Err(err) = result {
                warn!(error = %err, %role, "cannot give a synced role");
            }
        }
        for &role in remove {
            let result = self
                .client
                .remove_guild_member_role(server, user, Id::from(role))
                .await;
            if let Err(err) = result {
                warn!(error = %err, %role, "cannot take a synced role");
            }
        }
        if let Some(nickname) = nickname {
            let result = self
                .client
                .update_guild_member(server, user)
                .nick(Some(nickname))
                .await;
            if let Err(err) = result {
                warn!(error = %err, "cannot set a synced nickname");
            }
        }
    }
}

pub struct RoleJob {
    pub member: NonZeroU64,
    pub add: Vec<NonZeroU64>,
    pub remove: Vec<NonZeroU64>,
    pub nickname: Option<String>,
}

// Role calls run in their own task, one after another, so a full sync of a big guild never
// holds up chat and commands.
// The task ends once the sender is gone and the queue is empty, so a stop can wait for it.
pub fn spawn(
    token: String,
    channel: Option<NonZeroU64>,
) -> (mpsc::UnboundedSender<RoleJob>, JoinHandle<()>) {
    let (jobs, mut queue) = mpsc::unbounded_channel::<RoleJob>();
    let syncer = RoleSyncer::new(token, channel);
    let worker = tokio::spawn(async move {
        while let Some(job) = queue.recv().await {
            syncer
                .sync(job.member, &job.add, &job.remove, job.nickname.as_deref())
                .await;
        }
    });
    (jobs, worker)
}
