use std::num::NonZeroU64;
use std::sync::Arc;

use tracing::warn;
use twilight_http::Client;

use super::http::send;
use super::role_sync::{CallError, ServerCache};
use crate::bridge::MemberSearch;
use crate::telemetry;

// Discord's search matches the start of usernames and nicknames, so a short name can match
// many members before the exact one.
const SEARCH_LIMIT: u16 = 1000;

// Finds Discord members by username, for auto-links.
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
                warn!(error = %err, "cannot search the Discord members");
                telemetry::failed(&err);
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
}
