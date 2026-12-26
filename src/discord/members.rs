use std::num::NonZeroU64;
use std::sync::Arc;

use twilight_http::{Client, Response};
use twilight_model::guild::Member;
use twilight_model::id::Id;
use twilight_model::id::marker::GuildMarker;
use twilight_model::oauth::{Application, ApplicationFlags};

use super::avatar;
use super::http::{read_body, send};
use super::role_sync::{CallError, known_server};
use crate::bridge::{MemberSearch, ServerMember, ServerMemberRead};
use crate::telemetry;

// Discord's search matches the start of usernames and nicknames, so a short name can match
// many members before the exact one.
const SEARCH_LIMIT: u16 = 1000;

// Discord's largest page of server members.
const PAGE: u16 = 1000;

// Finds Discord members by username, for auto-links and Link members, and lists them for Link
// members.
pub struct MemberFinder {
    client: Arc<Client>,
}

impl MemberFinder {
    pub fn new(client: Arc<Client>) -> Self {
        Self { client }
    }

    pub async fn find(&self, server: Option<NonZeroU64>, username: &str) -> MemberSearch {
        let members = async {
            let server = known_server(server)?;
            let found = send(
                &self.client,
                self.client
                    .search_guild_members(server, username)
                    .limit(SEARCH_LIMIT),
            )
            .await?;
            read_body(found.models()).await
        }
        .await;
        let members = match members {
            Ok(members) => members,
            Err(err) => {
                telemetry::warn_failed!(err, "cannot search the Discord members");
                return MemberSearch::Failed;
            }
        };
        members
            .into_iter()
            .find(|member| !member.user.bot && member.user.name.eq_ignore_ascii_case(username))
            .map_or(MemberSearch::NoMember, |member| {
                MemberSearch::Member(server_member(member))
            })
    }

    // Reads the flags each time, so that an intent turned on while the bridge runs counts. On
    // 2026-12-22, a bot with the intent had GATEWAY_GUILD_MEMBERS_LIMITED, and a bot without it
    // had neither flag.
    pub async fn read_all(&self, server: Option<NonZeroU64>) -> ServerMemberRead {
        match before_list(application_flags(&self.client).await) {
            Some(read) => read,
            None => from_list(self.list(server).await),
        }
    }

    async fn list(&self, server: Option<NonZeroU64>) -> Result<Vec<ServerMember>, CallError> {
        list_members(&self.client, known_server(server)?, |member| {
            (!member.user.bot).then(|| server_member(member))
        })
        .await
    }
}

// What `keep` makes of each member of the server. Discord lists the members by ID, a page at a
// time, and only for a bot with the Server Members intent.
pub(super) async fn list_members<T>(
    client: &Client,
    server: Id<GuildMarker>,
    keep: impl Fn(Member) -> Option<T>,
) -> Result<Vec<T>, CallError> {
    let mut found = Vec::new();
    let mut after = None;
    loop {
        let mut request = client.guild_members(server).limit(PAGE);
        if let Some(after) = after {
            request = request.after(after);
        }
        let page = read_body(send(client, request).await?.models()).await?;
        let full = page.len() == usize::from(PAGE);
        after = page.last().map(|member| member.user.id);
        found.extend(page.into_iter().filter_map(&keep));
        if !full {
            return Ok(found);
        }
    }
}

pub(super) async fn application_flags(client: &Client) -> Result<ApplicationFlags, CallError> {
    flags_of(send(client, client.current_user_application()).await?).await
}

pub(super) async fn flags_of(
    application: Response<Application>,
) -> Result<ApplicationFlags, CallError> {
    let flags = read_body(application.model()).await?.flags;
    flags.ok_or_else(|| "Discord sent no flags".into())
}

pub(super) fn has_members_intent(flags: ApplicationFlags) -> bool {
    flags.intersects(
        ApplicationFlags::GATEWAY_GUILD_MEMBERS | ApplicationFlags::GATEWAY_GUILD_MEMBERS_LIMITED,
    )
}

fn server_member(member: Member) -> ServerMember {
    ServerMember {
        discord: member.user.id.into_nonzero(),
        avatar: avatar(&member.user),
        username: member.user.name,
        display_name: member.user.global_name,
        nickname: member.nick,
    }
}

// The answer when the application's flags rule out the member list, which Discord would refuse
// without the intent.
pub(super) fn before_list(flags: Result<ApplicationFlags, CallError>) -> Option<ServerMemberRead> {
    match flags {
        Ok(flags) if has_members_intent(flags) => None,
        Ok(_) => {
            tracing::warn!("cannot list the Discord members without the Server Members intent");
            Some(ServerMemberRead::NoIntent)
        }
        Err(err) => {
            telemetry::warn_failed!(err, "cannot read the Discord application's flags");
            Some(ServerMemberRead::Failed)
        }
    }
}

// Only a bot with the intent gets here, so a refused list says nothing about the intent.
pub(super) fn from_list(list: Result<Vec<ServerMember>, CallError>) -> ServerMemberRead {
    match list {
        Ok(found) => ServerMemberRead::Members(found),
        Err(err) => {
            telemetry::warn_failed!(err, "cannot list the Discord members");
            ServerMemberRead::Failed
        }
    }
}
