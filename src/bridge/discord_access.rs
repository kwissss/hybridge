use std::collections::HashMap;
use std::num::NonZeroU64;
use std::time::Instant;

use super::setting::Settings;
use super::{Action, Core};

// What the bot may do on one Discord server. The adapter sends it after each change that can
// change it, and before each panel input.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BotAccess {
    pub manage_roles: bool,
    pub manage_nicknames: bool,
    pub top_role: i64,
    pub role_positions: HashMap<NonZeroU64, i64>,
    // Whether the bot can view and post in each channel of the server.
    pub channels: HashMap<NonZeroU64, bool>,
    // Whether the bot has Manage Webhooks in each channel.
    pub webhooks: HashMap<NonZeroU64, bool>,
    pub avatar: Option<String>,
}

// The bot's access on each server that it is in. Only the bridge's server counts.
#[derive(Default)]
pub(super) struct DiscordAccess {
    servers: HashMap<NonZeroU64, BotAccess>,
    // Where /config was used last.
    config: Option<NonZeroU64>,
}

impl DiscordAccess {
    fn holding(&self, channel: Option<NonZeroU64>) -> Option<NonZeroU64> {
        let channel = channel?;
        self.servers
            .iter()
            .find(|(_, access)| access.channels.contains_key(&channel))
            .map(|(&server, _)| server)
    }
}

// The bot's access on the bridge's server. Before the adapter tells, everything counts as
// allowed.
pub(super) struct Access<'a> {
    settings: &'a Settings,
    bot: Option<&'a BotAccess>,
}

impl Access<'_> {
    pub(super) fn known(&self) -> bool {
        self.bot.is_some()
    }

    pub(super) fn can_post(&self, channel: NonZeroU64) -> bool {
        self.bot
            .is_none_or(|bot| bot.channels.get(&channel) != Some(&false))
    }

    fn postable(&self, channel: Option<NonZeroU64>) -> Option<NonZeroU64> {
        channel.filter(|&channel| self.can_post(channel))
    }

    pub(super) fn guild_channel(&self) -> Option<NonZeroU64> {
        self.postable(self.settings.guild_channel())
    }

    pub(super) fn officer_channel(&self) -> Option<NonZeroU64> {
        self.postable(self.settings.officer_channel())
    }

    pub(super) fn log_channel(&self) -> Option<NonZeroU64> {
        self.postable(self.settings.log_channel())
    }

    pub(super) fn waitlist_channel(&self) -> Option<NonZeroU64> {
        self.postable(self.settings.waitlist_channel())
    }

    // Where officers see what needs them.
    pub(super) fn officer_or_log_channel(&self) -> Option<NonZeroU64> {
        self.officer_channel().or(self.log_channel())
    }

    pub(super) fn manage_roles(&self) -> bool {
        self.bot.is_none_or(|bot| bot.manage_roles)
    }

    pub(super) fn manage_nicknames(&self) -> bool {
        self.bot.is_none_or(|bot| bot.manage_nicknames)
    }

    // Manage Webhooks in a bridge channel.
    pub(super) fn manage_webhooks(&self, channel: NonZeroU64) -> bool {
        self.bot
            .is_none_or(|bot| bot.webhooks.get(&channel) != Some(&false))
    }

    // The synced roles at or above the bot's highest role, which Discord does not let it give.
    pub(super) fn roles_above_bot(&self) -> Vec<NonZeroU64> {
        let Some(bot) = self.bot else {
            return Vec::new();
        };
        self.settings
            .managed_roles()
            .chain(self.settings.join_roles().iter().copied())
            .filter(|role| {
                bot.role_positions
                    .get(role)
                    .is_some_and(|&position| position >= bot.top_role)
            })
            .collect()
    }

    pub(super) fn avatar(&self) -> Option<String> {
        self.bot.and_then(|bot| bot.avatar.clone())
    }
}

impl Core {
    // The bridge's server holds the guild channel. Until a guild channel is set, or while no
    // server holds it, it is the server where /config was used last.
    pub(super) fn access(&self) -> Access<'_> {
        let access = &self.discord_access;
        let server = access
            .holding(self.settings.guild_channel())
            .or(access.config);
        Access {
            settings: &self.settings,
            bot: server.and_then(|server| access.servers.get(&server)),
        }
    }

    // The bot can be in more servers than the bridge's, and Manage Server in any of them would
    // open the panel. A deleted guild channel is in no server, so the bridge's own server can
    // still pick a new one. Before the setup, any server can.
    pub(super) fn is_other_server(&self, server: NonZeroU64) -> bool {
        self.discord_access
            .holding(self.settings.guild_channel())
            .is_some_and(|bridge| bridge != server)
    }

    // /config was used on a server that may set up the bridge.
    pub(super) fn config_used(&mut self, server: NonZeroU64, now: Instant) -> Vec<Action> {
        if self.is_other_server(server) {
            return vec![];
        }
        let able = self.able();
        self.discord_access.config = Some(server);
        self.start_able(able, now)
    }

    // A disabled feature starts once the bot may do what it needs.
    pub(super) fn bot_access(
        &mut self,
        server: NonZeroU64,
        access: BotAccess,
        now: Instant,
    ) -> Vec<Action> {
        let able = self.able();
        self.discord_access.servers.insert(server, access);
        let mut actions = self.start_able(able, now);
        if self.waitlist.sign_up_waits && self.access().known() {
            actions.extend(self.waitlist_moved(now));
        }
        actions
    }
}
