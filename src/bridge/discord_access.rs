use std::collections::HashMap;
use std::num::NonZeroU64;
use std::time::Instant;

use super::commands::failure_card;
use super::setting::Settings;
use super::{Action, Chat, Core, Interaction, Part, Response};

const OTHER_SERVER: &str = "This bridge belongs to another Discord server.";

// What the bot may do on one Discord server. The adapter sends it after each change that can
// change it, and before each slash command and press there.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BotAccess {
    pub manage_roles: bool,
    pub manage_nicknames: bool,
    pub owner: Option<NonZeroU64>,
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
    AddReactions,
    ReadMessageHistory,
    AttachFiles,
}

impl ChannelPermission {
    pub(super) fn name(self) -> &'static str {
        match self {
            ChannelPermission::ManageWebhooks => "Manage Webhooks",
            ChannelPermission::AddReactions => "Add Reactions",
            ChannelPermission::ReadMessageHistory => "Read Message History",
            ChannelPermission::AttachFiles => "Attach Files",
        }
    }
}

// The bot's access on each server that it is in. Only the bridge's server counts.
pub(super) struct DiscordAccess {
    pub(super) servers: HashMap<NonZeroU64, BotAccess>,
    // Where /config was first used.
    pub(super) pinned: Option<NonZeroU64>,
    // The server that the bot was removed from, while it was the bridge's.
    pub(super) left: Option<NonZeroU64>,
    // The slash commands that each server got or lost since the start.
    pub(super) commands: HashMap<NonZeroU64, Placed>,
    // The gateway login lacks the Server Members intent, so no event tells who joins a server.
    pub(super) joins_unseen: bool,
}

// The commands that the last call set on a server, and whether that call failed.
pub(super) struct Placed {
    shown: bool,
    failed: bool,
}

impl DiscordAccess {
    pub(super) fn new(pinned: Option<NonZeroU64>, left: Option<NonZeroU64>) -> Self {
        Self {
            servers: HashMap::new(),
            pinned,
            left,
            commands: HashMap::new(),
            joins_unseen: false,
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
// allowed. After a removal from the server, nothing does.
pub(super) struct Access<'a> {
    settings: &'a Settings,
    bot: Option<&'a BotAccess>,
    left: bool,
}

impl<'a> Access<'a> {
    pub(super) fn known(&self) -> bool {
        self.bot.is_some()
    }

    pub(super) fn bot(&self) -> Option<&'a BotAccess> {
        self.bot
    }

    fn allowed(&self, may: impl FnOnce(&BotAccess) -> bool) -> bool {
        !self.left && self.bot.is_none_or(may)
    }

    pub(super) fn can_post(&self, channel: NonZeroU64) -> bool {
        self.allowed(|bot| bot.channels.get(&channel) == Some(&true))
    }

    // The adapter lists every channel of the server, so a channel that it leaves out was deleted.
    pub(super) fn deleted(&self, channel: NonZeroU64) -> bool {
        self.bot
            .is_some_and(|bot| !bot.channels.contains_key(&channel))
    }

    // Unlike can_post, false until Discord says that the bot can view and post in it.
    pub(super) fn can_post_known(&self, channel: NonZeroU64) -> bool {
        self.bot
            .is_some_and(|bot| bot.channels.get(&channel) == Some(&true))
    }

    // The access lists no DM channel, so a card in a DM can always be edited.
    pub(super) fn can_edit_in(&self, channel: NonZeroU64) -> bool {
        self.allowed(|bot| bot.channels.get(&channel) != Some(&false))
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

    pub(super) fn link_channel(&self) -> Option<NonZeroU64> {
        self.postable(self.settings.link_channel())
    }

    // Where officers see what needs them.
    pub(super) fn officer_or_log_channel(&self) -> Option<NonZeroU64> {
        self.officer_channel().or(self.log_channel())
    }

    pub(super) fn manage_roles(&self) -> bool {
        self.allowed(|bot| bot.manage_roles)
    }

    pub(super) fn manage_nicknames(&self) -> bool {
        self.allowed(|bot| bot.manage_nicknames)
    }

    pub(super) fn has_in(&self, channel: NonZeroU64, permission: ChannelPermission) -> bool {
        self.allowed(|bot| bot.channel_permissions.get(&(channel, permission)) != Some(&false))
    }

    pub(super) fn icon(&self) -> Option<String> {
        self.bot.and_then(|bot| bot.icon.clone())
    }
}

impl Core {
    // The bridge's server comes from a variable, or else is where /config was first used.
    // Before that, a guild channel from a variable names it, also after the bot was removed.
    pub(super) fn bridge_server(&self) -> Option<NonZeroU64> {
        let access = &self.discord_access;
        self.settings
            .server()
            .or(access.pinned)
            .or_else(|| access.holding(self.settings.guild_channel()))
            .or(access.left)
    }

    pub(super) fn access(&self) -> Access<'_> {
        let server = self.bridge_server();
        Access {
            settings: &self.settings,
            bot: server.and_then(|server| self.discord_access.servers.get(&server)),
            left: self.server_left(),
        }
    }

    pub(super) fn chat_of(&self, channel: NonZeroU64) -> Option<Chat> {
        [Chat::Guild, Chat::Officer]
            .into_iter()
            .find(|&chat| self.bridge_channel(chat) == Some(channel))
    }

    pub(super) fn bridge_channel(&self, chat: Chat) -> Option<NonZeroU64> {
        match chat {
            Chat::Guild => self.access().guild_channel(),
            Chat::Officer => self.access().officer_channel(),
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

    // Only the bridge's server takes the slash commands, but before it is known, or after the bot
    // was removed from it, any server can run the first /config. A server gets them or loses them
    // once for each change.
    pub(super) fn place_commands(&mut self) -> Vec<Action> {
        let bridge = self
            .bridge_server()
            .filter(|_| !self.another_server_can_take_over());
        let mut servers: Vec<_> = self.discord_access.servers.keys().copied().collect();
        servers.sort();
        let raw = self.settings.raw_commands();
        let commands = &mut self.discord_access.commands;
        servers
            .into_iter()
            .filter_map(|server| {
                let shown = bridge.is_none_or(|bridge| bridge == server);
                if commands
                    .get(&server)
                    .is_some_and(|placed| placed.shown == shown)
                {
                    return None;
                }
                commands.insert(
                    server,
                    Placed {
                        shown,
                        failed: false,
                    },
                );
                Some(Action::SetCommands {
                    server,
                    shown,
                    raw: shown && raw,
                })
            })
            .collect()
    }

    // Another call at once would likely fail the same way, so the next access of the server
    // tries again. A refusal sends nothing, so the same call waits for a restart or a move.
    pub(super) fn commands_failed(&mut self, server: NonZeroU64, shown: bool) {
        if let Some(placed) = self.discord_access.commands.get_mut(&server)
            && placed.shown == shown
        {
            placed.failed = true;
        }
    }

    // A disabled feature starts once the bot may do what it needs.
    pub(super) fn bot_access(
        &mut self,
        server: NonZeroU64,
        access: BotAccess,
        now: Instant,
    ) -> Vec<Action> {
        let able = self.able();
        let above = self.bot_reach().synced_roles_out_of_reach();
        let sign_up_reached = self.sign_up_reached();
        let before = self.discord_access.servers.insert(server, access);
        if !self.is_other_server(server) {
            self.forget_ended_role_refusals(before.as_ref());
        }
        let returned = self.server_returned(server);
        self.end_group_without_access();
        let commands = &mut self.discord_access.commands;
        if commands.get(&server).is_some_and(|placed| placed.failed) {
            commands.remove(&server);
        }
        let mut actions: Vec<_> = returned.into_iter().collect();
        actions.extend(self.start_able(able, now));
        actions.extend(self.send_kept_removals());
        actions.extend(self.sync_roles_below_bot(&above));
        actions.extend(self.send_held_renames());
        actions.extend(self.waitlist_access(sign_up_reached, now));
        actions.extend(self.link_message_access());
        self.competitions.access_changed();
        actions
    }
}
