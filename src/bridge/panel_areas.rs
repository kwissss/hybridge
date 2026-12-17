use std::num::NonZeroU64;

use super::Core;
use super::commands::Level;
use super::panel_pages::{Area, Control};
use super::panel_view::{Block, Select, Style, button};
use super::setting::{Key, SettingValue};

impl Core {
    pub(super) fn area_page(&self, panel: NonZeroU64, area: Area, level: Level) -> Vec<Block> {
        let mut blocks = Vec::new();
        let field =
            |blocks: &mut Vec<Block>, key: Key, title: &str, note: &str, control: Option<Block>| {
                match self.locked(key) {
                    Some(variable) => blocks.push(Block::Text(format!(
                        "**{title}** 🔒 {}\n-# Set by `{variable}`, so it cannot change here.",
                        self.settings.get(key).describe(key)
                    ))),
                    None => {
                        blocks.push(Block::Text(format!("**{title}** · {note}")));
                        blocks.extend(control);
                    }
                }
            };
        let channel = |key: Key, placeholder: &str, selected: Option<NonZeroU64>| {
            Some(Block::Select(Select::Channel {
                id: Control::Set(key).id(panel),
                placeholder: placeholder.into(),
                selected,
            }))
        };
        let roles = |key: Key, placeholder: &str, selected: Vec<NonZeroU64>, max: u8| {
            Some(Block::Select(Select::Roles {
                id: Control::Set(key).id(panel),
                placeholder: placeholder.into(),
                selected,
                max,
            }))
        };
        let s = &self.settings;
        match area {
            Area::Channels => {
                blocks.push(Block::Text(
                    "## 💬 Channels\nPick a channel, or clear the menu for none. Changes apply at once."
                        .into(),
                ));
                blocks.push(Block::Divider { big: false });
                field(
                    &mut blocks,
                    Key::GuildChannel,
                    "Guild chat",
                    "the relay needs it",
                    channel(Key::GuildChannel, "Guild chat channel", s.guild_channel),
                );
                field(
                    &mut blocks,
                    Key::OfficerChannel,
                    "Officer chat",
                    "without it, officer chat is not relayed",
                    channel(
                        Key::OfficerChannel,
                        "Officer chat channel",
                        s.officer_channel,
                    ),
                );
                field(
                    &mut blocks,
                    Key::LogChannel,
                    "Log",
                    "alerts and audit entries",
                    channel(Key::LogChannel, "Log channel", s.log_channel),
                );
                field(
                    &mut blocks,
                    Key::NotificationChannel,
                    "Guild notifications",
                    "empty means the guild chat channel",
                    channel(
                        Key::NotificationChannel,
                        "Same as guild chat",
                        s.notification_channel,
                    ),
                );
            }
            Area::Access => {
                blocks.push(Block::Text(
                    "## 🛡️ Access\nMembers with these roles use officer or admin commands.".into(),
                ));
                blocks.push(Block::Divider { big: false });
                field(
                    &mut blocks,
                    Key::OfficerRoles,
                    "Officer roles",
                    "officer chat and moderation",
                    roles(
                        Key::OfficerRoles,
                        "Officer roles",
                        s.officer_roles.clone(),
                        25,
                    ),
                );
                field(
                    &mut blocks,
                    Key::AdminRoles,
                    "Admin roles",
                    "admin commands and this panel",
                    roles(Key::AdminRoles, "Admin roles", s.admin_roles.clone(), 25),
                );
                blocks.push(Block::Divider { big: false });
                blocks.push(Block::Text(
                    "### Daily limits\nEach officer can kick, mute, and ban this often in 24 hours. Admins have no limit.".into(),
                ));
                let limits = [
                    (Key::KickLimit, "Kicks", "with /kick"),
                    (Key::MuteLimit, "Mutes", "with /mute"),
                    (Key::BanLimit, "Bans", "with /ban and the Bans page"),
                ];
                for (key, name, note) in limits {
                    field(
                        &mut blocks,
                        key,
                        &format!("{name} · {}", s.get(key).describe(key)),
                        note,
                        Some(Block::Buttons(vec![button(
                            panel,
                            Control::Form(key),
                            &format!("Change {}", name.to_lowercase()),
                            Style::Secondary,
                        )])),
                    );
                }
                blocks.push(Block::Divider { big: false });
                blocks.push(Block::Text(
                    "### Approval requests\nAn officer's action waits in the officer channel until another officer or an admin approves it. Admins need no approval.".into(),
                ));
                let approvals = [
                    (Key::KickApproval, "Kicks", "with /kick"),
                    (Key::BanApproval, "Bans", "with /ban and the Bans page"),
                    (Key::DemoteApproval, "Demotions", "with /demote"),
                ];
                for (key, name, note) in approvals {
                    let on = s.get(key) == SettingValue::Flag(true);
                    field(
                        &mut blocks,
                        key,
                        name,
                        note,
                        Some(Block::Buttons(vec![button(
                            panel,
                            Control::Toggle(key),
                            &format!("{name}: {}", if on { "on" } else { "off" }),
                            if on { Style::Success } else { Style::Secondary },
                        )])),
                    );
                }
            }
            Area::Roles => {
                blocks.push(Block::Text(
                    "## 🎭 Role sync\nRoles and nicknames follow the linked accounts.".into(),
                ));
                blocks.push(Block::Divider { big: false });
                field(
                    &mut blocks,
                    Key::VerifiedRole,
                    "Verified role",
                    "every linked member",
                    roles(
                        Key::VerifiedRole,
                        "Verified role",
                        s.roles.verified.into_iter().collect(),
                        1,
                    ),
                );
                field(
                    &mut blocks,
                    Key::GuildMemberRole,
                    "Guild member role",
                    "linked members in the guild",
                    roles(
                        Key::GuildMemberRole,
                        "Guild member role",
                        s.roles.guild_member.into_iter().collect(),
                        1,
                    ),
                );
                match self.locked(Key::RankRoles) {
                    Some(_) => field(&mut blocks, Key::RankRoles, "Rank roles", "", None),
                    None => {
                        blocks.push(Block::Text(
                            "**Rank roles** · one role for each guild rank".into(),
                        ));
                        let mut ranks = self.roster_ranks();
                        for (rank, _) in &s.roles.ranks {
                            if !ranks.contains(rank) {
                                ranks.push(rank.clone());
                            }
                        }
                        if !self.roster_known() {
                            blocks.push(Block::Text(
                                if self.connections.minecraft() {
                                    "-# Reading the guild's ranks from its member list…"
                                } else {
                                    "-# The guild's ranks show once the bridge is connected to Hypixel."
                                }
                                .into(),
                            ));
                        }
                        for rank in ranks {
                            let selected = s
                                .roles
                                .ranks
                                .iter()
                                .filter(|(name, _)| *name == rank)
                                .map(|(_, role)| *role)
                                .collect();
                            blocks.push(Block::Select(Select::Roles {
                                id: Control::Rank(rank.clone()).id(panel),
                                placeholder: format!("Role for {rank}"),
                                selected,
                                max: 1,
                            }));
                        }
                    }
                }
                let on = s.roles.nicknames;
                field(
                    &mut blocks,
                    Key::SyncNicknames,
                    "Nickname sync",
                    "nicknames become Minecraft names",
                    Some(Block::Buttons(vec![button(
                        panel,
                        Control::Toggle(Key::SyncNicknames),
                        if on {
                            "Nicknames: on"
                        } else {
                            "Nicknames: off"
                        },
                        if on { Style::Success } else { Style::Secondary },
                    )])),
                );
                let on = s.auto_link;
                field(
                    &mut blocks,
                    Key::AutoLink,
                    "Auto-link",
                    "links guild members whose Hypixel profile names their Discord account, with the Hypixel API key",
                    Some(Block::Buttons(vec![button(
                        panel,
                        Control::Toggle(Key::AutoLink),
                        if on {
                            "Auto-link: on"
                        } else {
                            "Auto-link: off"
                        },
                        if on { Style::Success } else { Style::Secondary },
                    )])),
                );
            }
            Area::Relay => {
                blocks.push(Block::Text(
                    "## 📨 Relay\nHow messages cross between the game and Discord.".into(),
                ));
                blocks.push(Block::Divider { big: false });
                field(
                    &mut blocks,
                    Key::Prefix,
                    &format!("Command prefix `{}`", s.command_prefix),
                    "for commands in the game",
                    Some(Block::Buttons(vec![button(
                        panel,
                        Control::Form(Key::Prefix),
                        "Change prefix",
                        Style::Secondary,
                    )])),
                );
                field(
                    &mut blocks,
                    Key::LinkEncoder,
                    "Links",
                    "how Discord links appear in the game",
                    Some(Block::Select(Select::Choice {
                        id: Control::Set(Key::LinkEncoder).id(panel),
                        placeholder: "Pick one".into(),
                        options: vec![
                            ("Pridge links".into(), "pridge".into()),
                            ("[link] and [image]".into(), "none".into()),
                        ],
                        selected: if self.value(Key::LinkEncoder).is_some() {
                            "none"
                        } else {
                            "pridge"
                        }
                        .into(),
                    })),
                );
                field(
                    &mut blocks,
                    Key::FilteredWords,
                    &format!(
                        "Filtered words · {}",
                        self.settings
                            .get(Key::FilteredWords)
                            .describe(Key::FilteredWords)
                    ),
                    "hidden here, only you see them in the form",
                    Some(Block::Buttons(vec![button(
                        panel,
                        Control::Form(Key::FilteredWords),
                        "Edit filtered words",
                        Style::Secondary,
                    )])),
                );
            }
            Area::Notifications => {
                blocks.push(Block::Text("## 📣 Guild notifications\nJoins, leaves, promotions, and other guild notifications on Discord.".into()));
                blocks.push(Block::Divider { big: false });
                let on = s.notifications;
                let place = match (s.notification_channel, s.guild_channel) {
                    (Some(own), _) => format!("in <#{own}>, set under Channels"),
                    (None, Some(guild)) => format!("in the guild channel <#{guild}>"),
                    (None, None) => "but no guild channel is set, so nothing is posted".into(),
                };
                field(
                    &mut blocks,
                    Key::Notifications,
                    "Posting",
                    &place,
                    Some(Block::Buttons(vec![button(
                        panel,
                        Control::Toggle(Key::Notifications),
                        if on { "Posting: on" } else { "Posting: off" },
                        if on { Style::Success } else { Style::Secondary },
                    )])),
                );
            }
            Area::Hypixel => {
                blocks.push(Block::Text(format!(
                    "## 🔑 Hypixel\nAPI key: **{}**\n-# The key stays on the host and never passes through Discord. To set or change it, set `HYBRIDGE__HYPIXEL__API_KEY` and restart Hybridge.",
                    self.key_status()
                )));
            }
            Area::Motd => blocks.extend(self.motd_page(panel)),
            Area::Members => {
                blocks.extend(self.members_page(panel));
                if level == Level::Admin {
                    blocks.push(Block::Divider { big: false });
                    field(
                        &mut blocks,
                        Key::MaxInactivity,
                        &format!(
                            "Longest inactivity notice · {}",
                            s.get(Key::MaxInactivity).describe(Key::MaxInactivity)
                        ),
                        "members cannot set a longer one with /inactivity",
                        Some(Block::Buttons(vec![button(
                            panel,
                            Control::Form(Key::MaxInactivity),
                            "Change duration",
                            Style::Secondary,
                        )])),
                    );
                    blocks.push(Block::Buttons(vec![button(
                        panel,
                        Control::Area(Area::Purge),
                        "Purge members",
                        Style::Danger,
                    )]));
                }
            }
            Area::Bans => blocks.extend(self.bans_page(panel)),
            Area::Purge => blocks.extend(self.purge_page(panel)),
            Area::Joining => {
                blocks.push(Block::Text(
                    "## 🚪 Joining\nHow players get into the guild without an officer.".into(),
                ));
                // Officers see the queue, and only admins see the settings.
                if level < Level::Admin {
                    blocks.extend(self.queue_blocks(panel));
                    return blocks;
                }
                blocks.push(Block::Divider { big: false });
                let on = s.auto_accept;
                field(
                    &mut blocks,
                    Key::AutoAccept,
                    "Auto-accept",
                    "accepts join requests from linked players who are not banned",
                    Some(Block::Buttons(vec![button(
                        panel,
                        Control::Toggle(Key::AutoAccept),
                        if on {
                            "Auto-accept: on"
                        } else {
                            "Auto-accept: off"
                        },
                        if on { Style::Success } else { Style::Secondary },
                    )])),
                );
                field(
                    &mut blocks,
                    Key::MinLevel,
                    &format!(
                        "Minimum SkyBlock level · {}",
                        s.get(Key::MinLevel).describe(Key::MinLevel)
                    ),
                    "for auto-accept, checked with the Hypixel API",
                    Some(Block::Buttons(vec![button(
                        panel,
                        Control::Form(Key::MinLevel),
                        "Change level",
                        Style::Secondary,
                    )])),
                );
                field(
                    &mut blocks,
                    Key::WaitlistChannel,
                    "Waitlist",
                    "the sign-up message goes into this channel. Clear the menu to close the waitlist",
                    channel(
                        Key::WaitlistChannel,
                        "Waitlist sign-up channel",
                        s.waitlist_channel,
                    ),
                );
                let on = s.welcome;
                field(
                    &mut blocks,
                    Key::Welcome,
                    "Welcome message",
                    "greets each player who joins the guild, in guild chat",
                    Some(Block::Buttons(vec![button(
                        panel,
                        Control::Toggle(Key::Welcome),
                        if on { "Welcome: on" } else { "Welcome: off" },
                        if on { Style::Success } else { Style::Secondary },
                    )])),
                );
                field(
                    &mut blocks,
                    Key::WelcomeTemplate,
                    "Welcome template",
                    &s.get(Key::WelcomeTemplate).describe(Key::WelcomeTemplate),
                    Some(Block::Buttons(vec![button(
                        panel,
                        Control::Form(Key::WelcomeTemplate),
                        "Change message",
                        Style::Secondary,
                    )])),
                );
                blocks.extend(self.queue_blocks(panel));
            }
            Area::Overview => {}
        }
        blocks
    }
}
