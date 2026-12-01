use std::num::NonZeroU64;

use tracing::warn;
use twilight_http::Client;

use super::role_sync::{CallError, ServerCache};

// Discord's search matches the start of usernames and nicknames, so a short name can match
// many members before the exact one.
const SEARCH_LIMIT: u16 = 1000;

// Finds Discord members by username, for auto-links.
pub struct MemberFinder {
    client: Client,
    servers: ServerCache,
}

impl MemberFinder {
    pub fn new(token: String) -> Self {
        Self {
            client: Client::new(token),
            servers: ServerCache::default(),
        }
    }

    pub async fn find(&self, channel: Option<NonZeroU64>, username: &str) -> Option<NonZeroU64> {
        let server = self
            .servers
            .of(&self.client, channel)
            .await
            .inspect_err(|err| warn!(error = %err, "cannot find the Discord server for auto-links"))
            .ok()?;
        let members = async {
            self.client
                .search_guild_members(server, username)
                .limit(SEARCH_LIMIT)
                .await?
                .models()
                .await
                .map_err(CallError::from)
        }
        .await
        .inspect_err(|err| warn!(error = %err, "cannot search the Discord members"))
        .ok()?;
        members
            .into_iter()
            .find(|member| !member.user.bot && member.user.name.eq_ignore_ascii_case(username))
            .map(|member| member.user.id.into_nonzero())
    }
}
