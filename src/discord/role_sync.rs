use std::num::NonZeroU64;
use std::sync::Arc;

use super::http::send;
use crate::bridge::{Event, MemberRoles};
use crate::telemetry::{self, Linked, Traced};
use tokio::sync::{Mutex, mpsc};
use tokio::task::JoinHandle;
use tracing::{Instrument, info, warn};
use twilight_http::Client;
use twilight_http::error::{Error, ErrorType};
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
    // Whether Discord refused to set the nickname.
    pub async fn sync(
        &self,
        channel: Option<NonZeroU64>,
        member: NonZeroU64,
        add: &[NonZeroU64],
        remove: &[NonZeroU64],
        nickname: Option<&str>,
    ) -> bool {
        let server = match self.servers.of(&self.client, channel).await {
            Ok(server) => server,
            Err(err) => {
                warn!(error = %err, "cannot find the Discord server for the role sync");
                telemetry::failed(&err);
                return false;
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
                telemetry::failed(&err);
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
                telemetry::failed(&err);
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
            match result {
                Err(err) if refused(&err) => {
                    info!(error = %err, "Discord refuses to rename a member, so nickname sync skips them");
                    return true;
                }
                Err(err) => {
                    warn!(error = %err, "cannot set a synced nickname");
                    telemetry::failed(&err);
                }
                Ok(_) => {}
            }
        }
        false
    }

    pub async fn read_roles(&self, channel: Option<NonZeroU64>, member: NonZeroU64) -> MemberRoles {
        let read = async {
            let server = self.servers.of(&self.client, channel).await?;
            send(
                &self.client,
                self.client.guild_member(server, Id::from(member)),
            )
            .await?
            .model()
            .await
            .map_err(CallError::from)
        }
        .await;
        match read {
            Ok(found) => {
                MemberRoles::Roles(found.roles.into_iter().map(Id::into_nonzero).collect())
            }
            Err(err) => {
                warn!(error = %err, "cannot read the roles of a linked member");
                telemetry::failed(&err);
                MemberRoles::Failed
            }
        }
    }
}

// Discord answers 403 for the server owner and for a member whose highest role is above the
// bot's.
fn refused(err: &Error) -> bool {
    matches!(err.kind(), ErrorType::Response { status, .. } if status.get() == 403)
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

pub enum RoleJob {
    Sync {
        channel: Option<NonZeroU64>,
        member: NonZeroU64,
        add: Vec<NonZeroU64>,
        remove: Vec<NonZeroU64>,
        nickname: Option<String>,
    },
    ReadRoles {
        channel: Option<NonZeroU64>,
        member: NonZeroU64,
    },
}

// Role calls run in their own task, one after another, so a full sync of a big guild never
// holds up chat and commands. A guild has at most 125 members, so the queue holds a full sync,
// and the core waits for room only when syncs pile up.
// The task ends once the sender is gone and the queue is empty, so a stop can wait for it.
pub fn spawn(
    client: Arc<Client>,
    priority: Linked<Event>,
) -> (mpsc::Sender<Traced<RoleJob>>, JoinHandle<()>) {
    let (jobs, mut queue) = mpsc::channel::<Traced<RoleJob>>(256);
    let syncer = RoleSyncer::new(client);
    let worker = tokio::spawn(async move {
        while let Some(Traced { job, span }) = queue.recv().await {
            async {
                let event = match job {
                    RoleJob::Sync {
                        channel,
                        member,
                        add,
                        remove,
                        nickname,
                    } => syncer
                        .sync(channel, member, &add, &remove, nickname.as_deref())
                        .await
                        .then_some(Event::NicknameRefused(member)),
                    RoleJob::ReadRoles { channel, member } => {
                        let roles = syncer.read_roles(channel, member).await;
                        Some(Event::MemberRoles { member, roles })
                    }
                };
                if let Some(event) = event {
                    let _ = priority.send(event);
                }
            }
            .instrument(span)
            .await;
        }
    });
    (jobs, worker)
}
