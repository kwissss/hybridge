use std::num::NonZeroU64;

use tokio::sync::OnceCell;
use tracing::warn;
use twilight_http::Client;
use twilight_model::id::Id;
use twilight_model::id::marker::GuildMarker;

// Gives and takes the Discord roles and nicknames that follow the links.
pub struct RoleSyncer {
    client: Client,
    // The server of the guild bridge channel, which the role calls need.
    channel: NonZeroU64,
    server: OnceCell<Id<GuildMarker>>,
}

impl RoleSyncer {
    pub fn new(token: String, channel: NonZeroU64) -> Self {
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
                let channel = self
                    .client
                    .channel(Id::from(self.channel))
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
