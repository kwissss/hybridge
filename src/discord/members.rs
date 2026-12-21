use std::num::NonZeroU64;
use std::sync::Arc;

use twilight_http::Client;

use super::avatar;
use super::http::{send, status};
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

    // Discord lists the members by ID, a page at a time, and only for a bot with the Server
    // Members intent.
    pub async fn read_all(&self, channel: Option<NonZeroU64>) -> ServerMemberRead {
        let read =
            async {
                let server = self.servers.of(&self.client, channel).await?;
                let mut found = Vec::new();
                let mut after = None;
                loop {
                    let mut request = self.client.guild_members(server).limit(PAGE);
                    if let Some(after) = after {
                        request = request.after(after);
                    }
                    let page = match send(&self.client, request).await {
                        Err(err) if status(&err) == Some(403) => {
                            return Ok(None);
                        }
                        response => response?.models().await?,
                    };
                    let full = page.len() == usize::from(PAGE);
                    after = page.last().map(|member| member.user.id);
                    found.extend(page.into_iter().filter(|member| !member.user.bot).map(
                        |member| ServerMember {
                            discord: member.user.id.into_nonzero(),
                            avatar: avatar(&member.user),
                            username: member.user.name,
                            display_name: member.user.global_name,
                            nickname: member.nick,
                        },
                    ));
                    if !full {
                        return Ok::<_, CallError>(Some(found));
                    }
                }
            }
            .await;
        match read {
            Ok(Some(found)) => ServerMemberRead::Members(found),
            Ok(None) => {
                tracing::warn!("cannot list the Discord members without the Server Members intent");
                ServerMemberRead::NoIntent
            }
            Err(err) => {
                telemetry::warn_failed!(err, "cannot list the Discord members");
                ServerMemberRead::Failed
            }
        }
    }
}
