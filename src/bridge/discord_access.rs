use std::collections::{HashMap, HashSet};
use std::num::NonZeroU64;
use std::time::Instant;

use super::{Action, Core};

// What the bot may do on the Discord server. The adapter sends it after each change that can
// change it, and before each panel input.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BotAccess {
    pub manage_roles: bool,
    pub manage_nicknames: bool,
    pub top_role: i64,
    pub role_positions: HashMap<NonZeroU64, i64>,
    // Whether the bot can view and post in each channel.
    pub channels: HashMap<NonZeroU64, bool>,
    // Whether the bot has Manage Webhooks in each channel.
    pub webhooks: HashMap<NonZeroU64, bool>,
    // The channels of the bot's other servers.
    pub elsewhere: HashSet<NonZeroU64>,
    pub avatar: Option<String>,
}

impl Core {
    // The channel, unless the bot cannot view and post in it. Before the adapter tells, every
    // channel counts.
    pub(super) fn postable(&self, channel: Option<NonZeroU64>) -> Option<NonZeroU64> {
        channel.filter(|&channel| allowed(self.panels.access.as_ref(), POST, channel))
    }

    // Where officers see what needs them, when the bot can post there.
    pub(super) fn officer_or_log_channel(&self) -> Option<NonZeroU64> {
        self.postable(self.settings.officer_channel())
            .or(self.postable(self.settings.log_channel()))
    }

    // Whether the bot has a permission on the server. Before the adapter tells, it has.
    pub(super) fn bot_has(&self, permission: fn(&BotAccess) -> bool) -> bool {
        self.panels.access.as_ref().is_none_or(permission)
    }

    pub(super) fn may_use_webhooks(&self, channel: NonZeroU64) -> bool {
        allowed(self.panels.access.as_ref(), WEBHOOKS, channel)
    }

    // A disabled feature starts once the bot may do what it needs.
    pub(super) fn bot_access(&mut self, access: BotAccess, now: Instant) -> Vec<Action> {
        // The bot can be in more servers than the bridge's. Their access says nothing here.
        self.panels.from_other_server = self
            .settings
            .guild_channel()
            .is_some_and(|guild| access.elsewhere.contains(&guild));
        if self.panels.from_other_server {
            return vec![];
        }
        let before = self.disabled_lines();
        let able = self.able();
        self.panels.access = Some(access);
        let mut actions = self.start_able(able, now);
        if before != self.disabled_lines() {
            actions.extend(self.redraw_panels(|_| true));
        }
        actions
    }
}

type ChannelGrants = fn(&BotAccess) -> &HashMap<NonZeroU64, bool>;

const POST: ChannelGrants = |access| &access.channels;
const WEBHOOKS: ChannelGrants = |access| &access.webhooks;

fn allowed(access: Option<&BotAccess>, grants: ChannelGrants, channel: NonZeroU64) -> bool {
    access.is_none_or(|access| grants(access).get(&channel) != Some(&false))
}
