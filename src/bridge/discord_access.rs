use std::collections::HashMap;
use std::num::NonZeroU64;
use std::time::Instant;

use super::commands::failure_card;
use super::setting::Settings;
use super::{Action, Core, Interaction, Part, Response};

const OTHER_SERVER: &str = "This bridge belongs to another Discord server.";

// What the bot may do on one Discord server. The adapter sends it after each change that can
// change it, and before each slash command and press there.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BotAccess {
    pub manage_roles: bool,
    pub manage_nicknames: bool,
    pub top_role: i64,
    pub role_positions: HashMap<NonZeroU64, i64>,
    // Whether the bot can view and post in each channel of the server.
    pub channels: HashMap<NonZeroU64, bool>,
    // Whether the bot has each channel permission in each channel.
    pub channel_permissions: HashMap<(NonZeroU64, ChannelPermission), bool>,
    // The URL of the server's icon, which the overview shows.
    pub icon: Option<String>,
}

// A permission of the bot in one channel, other than to view and post there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChannelPermission {
    ManageWebhooks,
    EmbedLinks,
}

impl ChannelPermission {
    pub(super) fn name(self) -> &'static str {
        match self {
            ChannelPermission::ManageWebhooks => "Manage Webhooks",
            ChannelPermission::EmbedLinks => "Embed Links",
        }
    }
}

// The bot's access on each server that it is in. Only the bridge's server counts.
pub(super) struct DiscordAccess {
    pub(super) servers: HashMap<NonZeroU64, BotAccess>,
    // Where /config was first used.
    pub(super) pinned: Option<NonZeroU64>,
}

impl DiscordAccess {
    pub(super) fn new(pinned: Option<NonZeroU64>) -> Self {
        Self {
            servers: HashMap::new(),
            pinned,
        }
    }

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
            .is_none_or(|bot| bot.channels.get(&channel) == Some(&true))
    }

    // The adapter lists every channel and thread of the server, so a channel that it leaves out
    // was deleted.
    pub(super) fn deleted(&self, channel: NonZeroU64) -> bool {
        self.bot
            .is_some_and(|bot| !bot.channels.contains_key(&channel))
    }

    // Unlike can_post, false until Discord says that the bot can view and post in it.
    pub(super) fn can_post_known(&self, channel: NonZeroU64) -> bool {
        self.bot
            .is_some_and(|bot| bot.channels.get(&channel) == Some(&true))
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

    pub(super) fn has_in(&self, channel: NonZeroU64, permission: ChannelPermission) -> bool {
        self.bot
            .is_none_or(|bot| bot.channel_permissions.get(&(channel, permission)) != Some(&false))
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

    // Discord lets the bot change only a member whose roles are all below the bot's highest.
    pub(super) fn above_bot(&self, roles: &[NonZeroU64]) -> bool {
        let Some(bot) = self.bot else {
            return false;
        };
        roles.iter().any(|role| {
            bot.role_positions
                .get(role)
                .is_some_and(|&position| position >= bot.top_role)
        })
    }

    pub(super) fn icon(&self) -> Option<String> {
        self.bot.and_then(|bot| bot.icon.clone())
    }
}

impl Core {
    // The bridge's server comes from a variable, or else is where /config was first used.
    // Before that, a guild channel from a variable names it.
    fn bridge_server(&self) -> Option<NonZeroU64> {
        let access = &self.discord_access;
        self.settings
            .server()
            .or(access.pinned)
            .or_else(|| access.holding(self.settings.guild_channel()))
    }

    pub(super) fn access(&self) -> Access<'_> {
        let server = self.bridge_server();
        Access {
            settings: &self.settings,
            bot: server.and_then(|server| self.discord_access.servers.get(&server)),
        }
    }

    // The bot can be in more servers than the bridge's, and Manage Server in any of them would
    // open the panel. Before the first /config, any server can.
    pub(super) fn is_other_server(&self, server: NonZeroU64) -> bool {
        self.bridge_server().is_some_and(|bridge| bridge != server)
    }

    // A slash command or a button from another server. A DM has no server.
    pub(super) fn refuse_other_server(
        &self,
        server: Option<NonZeroU64>,
        interaction: &Interaction,
    ) -> Option<Vec<Action>> {
        server.filter(|&server| self.is_other_server(server))?;
        Some(vec![Action::Respond {
            interaction: interaction.clone(),
            response: Response::PrivateCard(failure_card("Not allowed", OTHER_SERVER)),
        }])
    }

    // The server of the first panel that opens becomes the bridge's server, unless a variable
    // names it.
    pub(super) fn pin_server(&mut self, server: NonZeroU64, now: Instant) -> Vec<Action> {
        if self.discord_access.pinned.is_some() || self.settings.server().is_some() {
            return vec![];
        }
        let able = self.able();
        self.discord_access.pinned = Some(server);
        let mut actions = vec![Action::Save(Part::BridgeServer(Some(server)))];
        actions.extend(self.start_able(able, now));
        actions
    }

    // A disabled feature starts once the bot may do what it needs.
    pub(super) fn bot_access(
        &mut self,
        server: NonZeroU64,
        access: BotAccess,
        now: Instant,
    ) -> Vec<Action> {
        let able = self.able();
        let above = self.access().roles_above_bot();
        self.discord_access.servers.insert(server, access);
        let mut actions = self.start_able(able, now);
        actions.extend(self.send_kept_removals());
        actions.extend(self.sync_roles_below_bot(&above));
        if self.waitlist.sign_up_waits && self.access().known() {
            actions.extend(self.waitlist_moved(now));
        }
        actions
    }
}
