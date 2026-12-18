use std::collections::{HashMap, HashSet};
use std::num::NonZeroU64;
use std::time::Instant;

use super::disabled::Disabled;
use super::panel_pages::Area;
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

    // Each feature that lacks a permission on Discord, such as a channel setting whose channel
    // the bot cannot view and post in.
    pub(super) fn discord_disabled(&self) -> Vec<Disabled> {
        let settings = &self.settings;
        let guild = settings.guild_channel();
        let channels = [
            ("The guild channel is", Area::Channels, guild),
            (
                "The officer channel is",
                Area::Channels,
                settings.officer_channel(),
            ),
            (
                "Guild notifications are",
                Area::Channels,
                settings
                    .notification_channel()
                    .filter(|&own| Some(own) != guild),
            ),
            (
                "The log channel is",
                Area::BridgeTopic,
                settings.log_channel(),
            ),
            ("Waitlist is", Area::Joining, settings.waitlist_channel()),
        ];
        let mut disabled: Vec<Disabled> = channels
            .into_iter()
            .filter_map(|(feature, area, channel)| {
                let channel = channel?;
                self.postable(Some(channel)).is_none().then(|| Disabled {
                    area,
                    line: format!("{feature} off until the bot can view and post in <#{channel}>."),
                    permission: None,
                })
            })
            .collect();
        let synced = settings.managed_roles().next().is_some() || !settings.join_roles().is_empty();
        if synced && !self.bot_has(|access| access.manage_roles) {
            disabled.push(Disabled {
                area: Area::Roles,
                line: "Give the bot Manage Roles to turn on role sync.".into(),
                permission: None,
            });
        }
        let bridge_channels = [settings.guild_channel(), settings.officer_channel()];
        if settings.chat_style().as_player()
            && let Some(channel) = bridge_channels
                .into_iter()
                .flatten()
                .find(|&channel| !self.may_use_webhooks(channel))
        {
            disabled.push(Disabled {
                area: Area::Relay,
                line: format!(
                    "Give the bot Manage Webhooks in <#{channel}> to use the chat style."
                ),
                permission: None,
            });
        }
        if settings.sync_nicknames() && !self.bot_has(|access| access.manage_nicknames) {
            disabled.push(Disabled {
                area: Area::Nicknames,
                line: "Give the bot Manage Nicknames to turn on nickname sync.".into(),
                permission: None,
            });
        }
        disabled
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
        let old = self.panels.access.replace(access);
        let gained = |channel: Option<NonZeroU64>| {
            channel.is_some_and(|channel| {
                !allowed(old.as_ref(), POST, channel) && self.postable(Some(channel)).is_some()
            })
        };
        let granted = |permission: fn(&BotAccess) -> bool| {
            old.as_ref().is_some_and(|old| !permission(old)) && self.bot_has(permission)
        };
        let roles = granted(|access| access.manage_roles);
        let nicknames = granted(|access| access.manage_nicknames);
        let webhooks_granted: Vec<NonZeroU64> = [
            self.settings.guild_channel(),
            self.settings.officer_channel(),
        ]
        .into_iter()
        .flatten()
        .filter(|&channel| {
            !allowed(old.as_ref(), WEBHOOKS, channel) && self.may_use_webhooks(channel)
        })
        .collect();
        let log = gained(self.settings.log_channel());
        let waitlist = self.settings.waitlist_channel();
        let sign_up = gained(waitlist) && self.waitlist_sign_up() != waitlist;
        let mut actions = Vec::new();
        if log {
            actions.push(Action::alert(self.status_card()));
        }
        if sign_up {
            actions.extend(self.waitlist_moved(now));
            self.read_slots(now);
        }
        for channel in webhooks_granted {
            self.forget_webhook_refusal(channel);
        }
        // Without Manage Nicknames, Discord refused every rename, so the refusals say nothing.
        if nicknames {
            self.forget_nickname_refusals();
        }
        if roles {
            actions.extend(self.manage_roles_granted());
        } else if nicknames {
            actions.extend(self.resync_all(&[]));
        }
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
