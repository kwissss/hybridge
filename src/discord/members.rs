use std::num::NonZeroU64;
use std::sync::Arc;

use twilight_http::Client;
use twilight_model::oauth::ApplicationFlags;

use super::avatar;
use super::http::send;
use super::role_sync::{CallError, ServerCache};
use crate::bridge::{MemberSearch, ServerMember, ServerMemberRead};
use crate::telemetry;

// Discord's search matches the start of usernames and nicknames, so a short name can match
// many members before the exact one.
const SEARCH_LIMIT: u16 = 1000;

// Discord's largest page of server members.
const PAGE: u16 = 1000;

// Finds Discord members by username, for auto-links, and lists them for Link members.
pub struct MemberFinder {
    client: Arc<Client>,
    servers: ServerCache,
}

impl MemberFinder {
    pub fn new(client: Arc<Client>) -> Self {
        Self {
            client,
            servers: ServerCache::default(),
        }
    }

    pub async fn find(&self, channel: Option<NonZeroU64>, username: &str) -> MemberSearch {
        let members = async {
            let server = self.servers.of(&self.client, channel).await?;
            send(
                &self.client,
                self.client
                    .search_guild_members(server, username)
                    .limit(SEARCH_LIMIT),
            )
            .await?
            .models()
            .await
            .map_err(CallError::from)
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
                MemberSearch::Member(member.user.id.into_nonzero())
            })
    }

    // Reads the flags each time, so that an intent turned on while the bridge runs counts. On
    // 2026-12-22, a bot with the intent had GATEWAY_GUILD_MEMBERS_LIMITED, and a bot without it
    // had neither flag.
    pub async fn read_all(&self, channel: Option<NonZeroU64>) -> ServerMemberRead {
        match before_list(self.flags().await) {
            Some(read) => read,
            None => from_list(self.list(channel).await),
        }
    }

    async fn flags(&self) -> Result<ApplicationFlags, CallError> {
        let response = send(&self.client, self.client.current_user_application()).await?;
        let flags = response.model().await?.flags;
        flags.ok_or_else(|| "Discord sent no flags".into())
    }

    // Discord lists the members by ID, a page at a time, and only for a bot with the Server
    // Members intent.
    async fn list(&self, channel: Option<NonZeroU64>) -> Result<Vec<ServerMember>, CallError> {
        let server = self.servers.of(&self.client, channel).await?;
        let mut found = Vec::new();
        let mut after = None;
        loop {
            let mut request = self.client.guild_members(server).limit(PAGE);
            if let Some(after) = after {
                request = request.after(after);
            }
            let page = send(&self.client, request).await?.models().await?;
            let full = page.len() == usize::from(PAGE);
            after = page.last().map(|member| member.user.id);
            found.extend(
                page.into_iter()
                    .filter(|member| !member.user.bot)
                    .map(|member| ServerMember {
                        discord: member.user.id.into_nonzero(),
                        avatar: avatar(&member.user),
                        username: member.user.name,
                        display_name: member.user.global_name,
                        nickname: member.nick,
                    }),
            );
            if !full {
                return Ok(found);
            }
        }
    }
}

// The answer when the application's flags rule out the member list, which Discord would refuse
// without the intent.
pub(super) fn before_list(flags: Result<ApplicationFlags, CallError>) -> Option<ServerMemberRead> {
    let intent =
        ApplicationFlags::GATEWAY_GUILD_MEMBERS | ApplicationFlags::GATEWAY_GUILD_MEMBERS_LIMITED;
    match flags {
        Ok(flags) if flags.intersects(intent) => None,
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
