use std::num::NonZeroU64;
use std::sync::Arc;

use super::http::send;
use crate::bridge::{Event, MemberRoles, NamedMember, NicknameRead, ROLE_QUEUE, SyncOutcome};
use crate::telemetry::{self, Linked, Traced};
use tokio::sync::{Mutex, mpsc};
use tokio::task::JoinHandle;
use tracing::{Instrument, info};
use twilight_http::Client;
use twilight_http::api_error::{ApiError, GeneralApiError};
use twilight_http::error::{Error, ErrorType};
use twilight_http::request::AuditLogReason;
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

    // A role the bot may not give only fails that one call. A member who left fails them all.
    // One read of the member leaves out the calls that would change nothing.
    pub async fn sync(
        &self,
        channel: Option<NonZeroU64>,
        member: NonZeroU64,
        add: &[NonZeroU64],
        remove: &[NonZeroU64],
        rename: Option<(&str, &[NonZeroU64])>,
        reason: &str,
    ) -> SyncOutcome {
        if add.is_empty() && remove.is_empty() && rename.is_none() {
            return SyncOutcome::Done;
        }
        let server = match self.servers.of(&self.client, channel).await {
            Ok(server) => server,
            Err(err) => {
                telemetry::warn_failed!(err, "cannot find the Discord server for the role sync");
                return SyncOutcome::Failed;
            }
        };
        let user = Id::from(member);
        let read = match send(&self.client, self.client.guild_member(server, user)).await {
            Err(err) if not_on_server(&err) => return SyncOutcome::NotOnServer,
            Err(err) => Err(CallError::from(err)),
            Ok(response) => response.model().await.map_err(CallError::from),
        };
        let found = match read {
            Ok(found) => found,
            Err(err) => {
                telemetry::warn_failed!(err, "cannot read a member for the role sync");
                return SyncOutcome::Failed;
            }
        };
        let roles: Vec<NonZeroU64> = found.roles.into_iter().map(Id::into_nonzero).collect();
        let Changes {
            add,
            remove,
            nickname,
            name_kept,
        } = changes(&roles, found.nick.as_deref(), add, remove, rename);
        let mut outcome = SyncOutcome::Done;
        for role in add {
            let result = send(
                &self.client,
                self.client
                    .add_guild_member_role(server, user, Id::from(role))
                    .reason(reason),
            )
            .await;
            if let Err(err) = result {
                if not_on_server(&err) {
                    return SyncOutcome::NotOnServer;
                }
                telemetry::warn_failed!(err, %role, "cannot give a synced role");
                outcome = SyncOutcome::Failed;
            }
        }
        for role in remove {
            let result = send(
                &self.client,
                self.client
                    .remove_guild_member_role(server, user, Id::from(role))
                    .reason(reason),
            )
            .await;
            if let Err(err) = result {
                if not_on_server(&err) {
                    return SyncOutcome::NotOnServer;
                }
                telemetry::warn_failed!(err, %role, "cannot take a synced role");
                outcome = SyncOutcome::Failed;
            }
        }
        if name_kept {
            return match outcome {
                SyncOutcome::Done => SyncOutcome::NameKept,
                failed => failed,
            };
        }
        if let Some(nickname) = nickname {
            let result = send(
                &self.client,
                self.client
                    .update_guild_member(server, user)
                    .nick(Some(nickname))
                    .reason(reason),
            )
            .await;
            match result {
                Err(err) if refused(&err) => {
                    info!(error = %err, "Discord refuses to rename a member, so nickname sync skips them");
                    return SyncOutcome::NicknameRefused;
                }
                Err(err) if not_on_server(&err) => return SyncOutcome::NotOnServer,
                Err(err) => {
                    telemetry::warn_failed!(err, "cannot set a synced nickname");
                    outcome = SyncOutcome::Failed;
                }
                Ok(_) => {}
            }
        }
        outcome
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
                telemetry::warn_failed!(err, "cannot read the roles of a linked member");
                MemberRoles::Failed
            }
        }
    }
}

impl RoleSyncer {
    // A member who is not on the server is left out.
    pub async fn read_nicknames(
        &self,
        channel: Option<NonZeroU64>,
        members: &[NonZeroU64],
    ) -> NicknameRead {
        let read = async {
            let server = self.servers.of(&self.client, channel).await?;
            let mut found = Vec::new();
            for &member in members {
                let response = match send(
                    &self.client,
                    self.client.guild_member(server, Id::from(member)),
                )
                .await
                {
                    Err(err) if not_on_server(&err) => continue,
                    response => response?,
                };
                let read = response.model().await?;
                found.push(NamedMember {
                    member,
                    name: read
                        .nick
                        .or(read.user.global_name)
                        .unwrap_or(read.user.name),
                    roles: read.roles.into_iter().map(Id::into_nonzero).collect(),
                });
            }
            Ok::<_, CallError>(found)
        }
        .await;
        match read {
            Ok(found) => NicknameRead::Members(found),
            Err(err) => {
                telemetry::warn_failed!(err, "cannot read the nicknames of the linked members");
                NicknameRead::Failed
            }
        }
    }
}

// The calls that a sync needs for a member who has these roles and this nickname. A rename
// comes with the roles that keep the member's name, because Discord refuses to rename a member
// with one of them. `name_kept` says that the sync skips the rename for that reason.
#[derive(Debug, Default, PartialEq)]
pub struct Changes<'a> {
    pub add: Vec<NonZeroU64>,
    pub remove: Vec<NonZeroU64>,
    pub nickname: Option<&'a str>,
    pub name_kept: bool,
}

pub fn changes<'a>(
    roles: &[NonZeroU64],
    nick: Option<&str>,
    add: &[NonZeroU64],
    remove: &[NonZeroU64],
    rename: Option<(&'a str, &[NonZeroU64])>,
) -> Changes<'a> {
    let nickname = rename
        .map(|(nickname, _)| nickname)
        .filter(|&wanted| nick != Some(wanted));
    let name_kept = nickname.is_some()
        && rename.is_some_and(|(_, roles_out_of_reach)| {
            roles.iter().any(|role| roles_out_of_reach.contains(role))
        });
    Changes {
        add: (add.iter().copied())
            .filter(|role| !roles.contains(role))
            .collect(),
        remove: (remove.iter().copied())
            .filter(|role| roles.contains(role))
            .collect(),
        nickname: nickname.filter(|_| !name_kept),
        name_kept,
    }
}

// Discord answers 403 for the server owner and for a member whose highest role is above the
// bot's.
fn refused(err: &Error) -> bool {
    matches!(err.kind(), ErrorType::Response { status, .. } if status.get() == 403)
}

// Discord's code for a member who is not on the server.
const UNKNOWN_MEMBER: u64 = 10007;

fn not_on_server(err: &Error) -> bool {
    matches!(
        err.kind(),
        ErrorType::Response {
            error: ApiError::General(GeneralApiError {
                code: UNKNOWN_MEMBER,
                ..
            }),
            ..
        }
    )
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
        roles_out_of_reach: Vec<NonZeroU64>,
        in_run: bool,
        reason: String,
    },
    ReadRoles {
        channel: Option<NonZeroU64>,
        member: NonZeroU64,
    },
    ReadNicknames {
        channel: Option<NonZeroU64>,
        members: Vec<NonZeroU64>,
    },
}

impl RoleJob {
    // The answer of a job that panicked, which the core waits for as for any answer.
    fn failed(&self) -> Option<Event> {
        match *self {
            RoleJob::Sync {
                member,
                in_run: true,
                ..
            } => Some(Event::MemberSynced {
                member,
                outcome: SyncOutcome::Failed,
            }),
            RoleJob::Sync { .. } => None,
            RoleJob::ReadRoles { member, .. } => Some(Event::MemberRoles {
                member,
                roles: MemberRoles::Failed,
            }),
            RoleJob::ReadNicknames { .. } => Some(Event::Nicknames(NicknameRead::Failed)),
        }
    }
}

// Role calls run in their own task, one after another, so a full sync of a big guild never
// holds up chat and commands. After each job, the task asks the core for one more, and the core
// keeps the rest. Each job runs on a task of its own, so a panic ends only its job.
// The task ends once the sender is gone and the queue is empty, so a stop can wait for it.
pub fn spawn(
    client: Arc<Client>,
    priority: Linked<Event>,
) -> (mpsc::Sender<Traced<RoleJob>>, JoinHandle<()>) {
    let (jobs, mut queue) = mpsc::channel::<Traced<RoleJob>>(ROLE_QUEUE);
    let syncer = Arc::new(RoleSyncer::new(client));
    let worker = tokio::spawn(async move {
        while let Some(Traced { job, span }) = queue.recv().await {
            let failed = job.failed();
            let syncer = syncer.clone();
            let run = async move { run(&syncer, job).await }.instrument(span.clone());
            if let Some(event) = tokio::spawn(run).await.unwrap_or(failed) {
                span.in_scope(|| priority.send(event));
            }
            span.in_scope(|| priority.send(Event::RoleJobDone));
        }
    });
    (jobs, worker)
}

async fn run(syncer: &RoleSyncer, job: RoleJob) -> Option<Event> {
    match job {
        RoleJob::Sync {
            channel,
            member,
            add,
            remove,
            nickname,
            roles_out_of_reach,
            in_run,
            reason,
        } => {
            let rename = nickname
                .as_deref()
                .map(|nickname| (nickname, &roles_out_of_reach[..]));
            let outcome = syncer
                .sync(channel, member, &add, &remove, rename, &reason)
                .await;
            match (in_run, outcome) {
                (true, outcome) => Some(Event::MemberSynced { member, outcome }),
                (false, SyncOutcome::NicknameRefused) => Some(Event::NicknameRefused(member)),
                (false, _) => None,
            }
        }
        RoleJob::ReadRoles { channel, member } => {
            let roles = syncer.read_roles(channel, member).await;
            Some(Event::MemberRoles { member, roles })
        }
        RoleJob::ReadNicknames { channel, members } => Some(Event::Nicknames(
            syncer.read_nicknames(channel, &members).await,
        )),
    }
}
