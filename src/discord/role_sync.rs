use std::num::NonZeroU64;
use std::sync::Arc;

use super::http::{read_body, send, status};
use super::linked_members::LinkedMembers;
use crate::bridge::{
    Event, MemberSync, NamedMember, NicknameRead, NicknameResult, ROLE_QUEUE, RoleResult,
    SyncOutcome,
};
use crate::telemetry::{self, Linked, Traced};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tracing::Instrument;
use twilight_http::Client;
use twilight_http::api_error::{ApiError, GeneralApiError};
use twilight_http::error::{Error, ErrorType};
use twilight_http::request::AuditLogReason;
use twilight_model::id::Id;
use twilight_model::id::marker::GuildMarker;

// Gives and takes the Discord roles and nicknames that follow the links.
pub struct RoleSyncer {
    client: Arc<Client>,
}

impl RoleSyncer {
    pub fn new(client: Arc<Client>) -> Self {
        Self { client }
    }

    // A role that Discord does not change only fails that one call. A member who left fails them
    // all. One read of the member leaves out the calls that would change nothing.
    pub async fn sync(&self, sync: &MemberSync) -> SyncOutcome {
        let (add, remove, reason) = (&sync.add[..], &sync.remove[..], &sync.reason[..]);
        if !sync.changes_anything() {
            return role_answer(add, remove, &[], NicknameResult::Done);
        }
        let failed = || SyncOutcome::failed(add, remove, sync.nickname.is_some());
        let server = match known_server(sync.server) {
            Ok(server) => server,
            Err(err) => {
                telemetry::warn_failed!(err, "cannot find the Discord server for the role sync");
                return failed();
            }
        };
        let user = Id::from(sync.member);
        let read = match send(&self.client, self.client.guild_member(server, user)).await {
            Err(err) if not_on_server(&err) => return SyncOutcome::NotOnServer,
            Err(err) => Err(CallError::from(err)),
            Ok(response) => read_body(response.model()).await,
        };
        let found = match read {
            Ok(found) => found,
            Err(err) => {
                telemetry::warn_failed!(err, "cannot read a member for the role sync");
                return failed();
            }
        };
        let roles: Vec<NonZeroU64> = found.roles.into_iter().map(Id::into_nonzero).collect();
        let calls = calls(sync, &roles, found.nick.as_deref());
        let mut name_kept = calls.name_kept;
        let mut unchanged = Vec::new();
        for role in calls.add {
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
                unchanged.push((role, role_failure(status(&err))));
            }
        }
        for role in calls.remove {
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
                // The member still has the role, so it still keeps their name.
                name_kept |= sync.nickname.is_some() && sync.roles_keeping_name.contains(&role);
                unchanged.push((role, role_failure(status(&err))));
            }
        }
        let mut renamed = NicknameResult::Done;
        if name_kept {
            renamed = NicknameResult::Kept;
        } else if let Some(nickname) = calls.nickname {
            let result = send(
                &self.client,
                self.client
                    .update_guild_member(server, user)
                    .nick(Some(nickname))
                    .reason(reason),
            )
            .await;
            match result {
                // Discord refuses to rename the server owner and a member whose highest role is
                // above the bot's.
                Err(err) if status(&err) == Some(403) => {
                    telemetry::log_error!(
                        info,
                        err,
                        "Discord refuses to rename a member, so nickname sync skips them"
                    );
                    renamed = NicknameResult::Refused;
                }
                Err(err) if not_on_server(&err) => return SyncOutcome::NotOnServer,
                Err(err) => {
                    telemetry::warn_failed!(err, "cannot set a synced nickname");
                    renamed = NicknameResult::Failed;
                }
                Ok(_) => {}
            }
        }
        role_answer(add, remove, &unchanged, renamed)
    }
}

// What a failed role call means, from the status of Discord's answer, if one came.
pub fn role_failure(status: Option<u16>) -> RoleResult {
    if status == Some(403) {
        RoleResult::Refused
    } else {
        RoleResult::Failed
    }
}

// The answer for each role that the sync asked for. A role without a failed call is as the sync
// wants it, also when the member needed no call.
pub fn role_answer(
    add: &[NonZeroU64],
    remove: &[NonZeroU64],
    unchanged: &[(NonZeroU64, RoleResult)],
    nickname: NicknameResult,
) -> SyncOutcome {
    let answers = |roles: &[NonZeroU64]| {
        (roles.iter())
            .map(|&role| {
                let failure = unchanged.iter().find(|(failed, _)| *failed == role);
                (
                    role,
                    failure.map_or(RoleResult::Done, |(_, result)| *result),
                )
            })
            .collect()
    };
    SyncOutcome::Answered {
        given: answers(add),
        taken: answers(remove),
        nickname,
    }
}

impl RoleSyncer {
    // A member who is not on the server is left out.
    pub async fn read_nicknames(
        &self,
        server: Option<NonZeroU64>,
        members: &[NonZeroU64],
    ) -> NicknameRead {
        let read = async {
            let server = known_server(server)?;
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
                let read = read_body(response.model()).await?;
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
// comes with the roles that keep the member's name, and a member who has one of them after the
// role changes is not renamed. `name_kept` says that the sync skips the rename for that reason.
#[derive(Debug, Default, PartialEq)]
pub struct Changes<'a> {
    pub add: Vec<NonZeroU64>,
    pub remove: Vec<NonZeroU64>,
    pub nickname: Option<&'a str>,
    pub name_kept: bool,
}

impl Changes<'_> {
    pub fn change_anything(&self) -> bool {
        !self.add.is_empty() || !self.remove.is_empty() || self.nickname.is_some()
    }
}

pub fn calls<'a>(sync: &'a MemberSync, roles: &[NonZeroU64], nick: Option<&str>) -> Changes<'a> {
    let rename =
        (sync.nickname.as_deref()).map(|nickname| (nickname, &sync.roles_keeping_name[..]));
    changes(roles, nick, &sync.add, &sync.remove, rename)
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
        && rename.is_some_and(|(_, keeping)| {
            (roles.iter().filter(|role| !remove.contains(role)))
                .chain(add)
                .any(|role| keeping.contains(role))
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

// The core names no server before it knows the bridge's server.
pub fn known_server(server: Option<NonZeroU64>) -> Result<Id<GuildMarker>, CallError> {
    server
        .map(Id::from)
        .ok_or_else(|| "the bridge's Discord server is not known yet".into())
}

pub enum RoleJob {
    Sync(MemberSync),
    ReadNicknames {
        server: Option<NonZeroU64>,
        members: Vec<NonZeroU64>,
    },
}

impl RoleJob {
    // The answer of a job that panicked or was lost, which the core waits for as for any answer.
    pub fn failed(&self) -> Event {
        match self {
            RoleJob::Sync(sync) => synced(
                sync,
                SyncOutcome::failed(&sync.add, &sync.remove, sync.nickname.is_some()),
            ),
            RoleJob::ReadNicknames { server, .. } => Event::Nicknames {
                server: *server,
                read: NicknameRead::Failed,
            },
        }
    }
}

// A job in the role sync queue. Each one frees its place with Event::RoleJobDone.
pub enum QueuedJob {
    // Ahead of the role syncs of these members. The core waits for no answer to it.
    ReadLinkedMembers {
        server: Option<NonZeroU64>,
        members: Vec<NonZeroU64>,
    },
    Answered(RoleJob),
}

impl QueuedJob {
    // The answer that the core waits for when the job panicked or was lost, if it waits for one.
    pub fn failed(&self) -> Option<Event> {
        match self {
            QueuedJob::ReadLinkedMembers { .. } => None,
            QueuedJob::Answered(job) => Some(job.failed()),
        }
    }
}

// Role calls run in their own task, one after another, so a full sync of a big guild never
// holds up chat and commands. After each job, the task asks the core for one more, and the core
// keeps the rest. Each job runs on a task of its own, so a panic ends only its job. What a read
// of the linked members found goes once the queue is empty, so no later sync uses it.
// The task ends once the sender is gone and the queue is empty, so a stop can wait for it.
pub fn spawn(
    client: Arc<Client>,
    priority: Linked<Event>,
) -> (mpsc::Sender<Traced<QueuedJob>>, JoinHandle<()>) {
    let (jobs, mut queue) = mpsc::channel::<Traced<QueuedJob>>(ROLE_QUEUE);
    let syncer = Arc::new(RoleSyncer::new(client.clone()));
    let worker = tokio::spawn(async move {
        let mut linked = LinkedMembers::default();
        while let Some(queued) = queue.recv().await {
            let (job, span) = queued.start(crate::instruments::Queue::RoleSync);
            match job {
                QueuedJob::ReadLinkedMembers { server, members } => {
                    let client = client.clone();
                    let read = async move { LinkedMembers::read(&client, server, &members).await };
                    linked =
                        (tokio::spawn(read.instrument(span.clone())).await).unwrap_or_default();
                }
                QueuedJob::Answered(job) => {
                    let known = match &job {
                        RoleJob::Sync(sync) => {
                            linked.answer(sync).map(|outcome| synced(sync, outcome))
                        }
                        RoleJob::ReadNicknames { .. } => None,
                    };
                    let event = match known {
                        Some(event) => event,
                        None => {
                            let failed = job.failed();
                            let syncer = syncer.clone();
                            let run = async move { run(&syncer, job).await };
                            (tokio::spawn(run.instrument(span.clone())).await).unwrap_or(failed)
                        }
                    };
                    span.in_scope(|| priority.send(event));
                }
            }
            if queue.is_empty() {
                linked = LinkedMembers::default();
            }
            span.in_scope(|| priority.send(Event::RoleJobDone));
        }
    });
    (jobs, worker)
}

fn synced(sync: &MemberSync, outcome: SyncOutcome) -> Event {
    Event::MemberSynced {
        server: sync.server,
        member: sync.member,
        in_run: sync.in_run,
        outcome,
    }
}

async fn run(syncer: &RoleSyncer, job: RoleJob) -> Event {
    match job {
        RoleJob::Sync(sync) => synced(&sync, syncer.sync(&sync).await),
        RoleJob::ReadNicknames { server, members } => Event::Nicknames {
            server,
            read: syncer.read_nicknames(server, &members).await,
        },
    }
}
