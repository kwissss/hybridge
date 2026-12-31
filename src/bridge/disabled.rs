use std::num::NonZeroU64;
use std::time::Instant;

use super::commands::accept::ACCEPT;
use super::commands::invite::INVITE;
use super::commands::kick::KICK;
use super::commands::set_rank::SETRANK;
use super::commands::{Definition, guild};
use super::discord_access::{Access, ChannelPermission};
use super::game_permissions::GamePermission;
use super::link_message::LinkMessage;
use super::panel_pages::{Area, Control};
use super::panel_view::{Block, Style, button};
use super::setting::{KEYS, Key, Settings};
use super::waitlist::Waitlist;
use super::{Action, AlertKind, Core, Mark, RankRule};

// A feature that the bridge runs only while it has what the feature needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Feature {
    GuildChannel,
    OfficerChannel,
    LogChannel,
    Waitlist,
    LinkMessage,
    RoleSync,
    ChatLook,
    LargeHead,
    NicknameSync,
    AutoAccept,
    WaitlistOffers,
    AutoRanks,
    BanKicks,
    MotdChanges,
}

impl Feature {
    // The setting whose row shows the feature's line, or None for a feature of the whole page.
    fn setting(self) -> Option<Key> {
        use Feature::*;
        match self {
            GuildChannel => Some(Key::GuildChannel),
            OfficerChannel => Some(Key::OfficerChannel),
            LogChannel => Some(Key::LogChannel),
            Waitlist | WaitlistOffers => Some(Key::WaitlistChannel),
            LinkMessage => Some(Key::LinkChannel),
            ChatLook => Some(Key::ChatLook),
            LargeHead => Some(Key::CardHead),
            NicknameSync => Some(Key::SyncNicknames),
            AutoAccept => Some(Key::AutoAccept),
            AutoRanks => Some(Key::AutoRanks),
            RoleSync | BanKicks | MotdChanges => None,
        }
    }
}

// What a feature needs. A Discord need clears with the next access that grants it. A game need
// clears with a read of the permissions that lists it, a day after Hypixel or a read refused it,
// on Check again, or when the bridge account's rank changes. The need for a key clears only with a
// restart, because only the host sets the keys.
enum Need {
    // A channel that the bot can view and post in.
    Post(Option<NonZeroU64>),
    // A permission of the bot on the Discord server, by its name.
    Discord(&'static str, fn(&Access) -> bool),
    // A permission of the bot in each bridge channel.
    Channels(ChannelPermission, Vec<NonZeroU64>),
    // A guild permission of the bridge account's rank.
    Game(GamePermission),
    // One of the two Hypixel keys, also one that Hypixel rejects.
    HypixelKey,
}

// What a feature does when it can start. Starts run in this order, each once.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Start {
    StatusCard,
    SignUp,
    LinkMessage,
    ForgetWebhookRefusals,
    ForgetNicknameRefusals,
    Resync,
    CheckSlots,
    RunRanksAgain,
}

struct Row {
    feature: Feature,
    area: Area,
    // Whether an admin has the feature on, so that its page shows it as disabled.
    on: bool,
    need: Need,
    // The feature and its verb, such as "Role sync is".
    what: &'static str,
    // The settings that the feature runs with. A new value starts it again.
    keys: fn(Key) -> bool,
    // Whether the feature runs with the rank rules, so that confirmed rules start it again.
    rules: bool,
    starts: &'static [Start],
}

fn row(feature: Feature, area: Area, on: bool, need: Need, what: &'static str) -> Row {
    Row {
        feature,
        area,
        on,
        need,
        what,
        keys: |_| false,
        rules: false,
        starts: &[],
    }
}

// A feature that runs a guild command needs the permission that the command's entry names.
fn runs(definition: &Definition) -> Need {
    let permission = guild::of(definition).permission;
    Need::Game(permission.expect("a feature runs only a guild command that needs a permission"))
}

fn channel(feature: Feature, area: Area, channel: Option<NonZeroU64>, what: &'static str) -> Row {
    row(feature, area, channel.is_some(), Need::Post(channel), what)
}

// A feature that the bridge does not run until it has the permission or the key that the feature
// needs. Admins can still set it up, except for the rank rules without a key. A command that an
// officer types, such as /kick, is no such feature: it still goes to Hypixel, and the officer gets
// the refusal. Only its button on the member card turns grey.
pub(super) struct Disabled {
    pub(super) feature: Feature,
    pub(super) area: Area,
    // The feature and its verb, such as "Role sync is".
    what: &'static str,
    // What to grant to turn it on, such as "until the bot has Manage Roles.".
    until: String,
    // A permission in the game, which Check again tries at once.
    pub(super) permission: Option<GamePermission>,
}

// What each feature had before a change, so that the features that it lets run can start.
pub(super) struct Able {
    settings: Settings,
    rules: Vec<RankRule>,
    met: Vec<bool>,
}

impl Core {
    fn rows(&self) -> Vec<Row> {
        use Feature::*;
        let settings = &self.settings;
        let guild = settings.guild_channel();
        let officer = settings.officer_channel();
        let waitlist = settings.waitlist_channel();
        let link = settings.link_channel();
        let roles = Need::Discord("Manage Roles", |access| access.manage_roles());
        let nicknames = Need::Discord("Manage Nicknames", |access| access.manage_nicknames());
        let bridge: Vec<NonZeroU64> = [guild, officer].into_iter().flatten().collect();
        let in_bridge = |permission| Need::Channels(permission, bridge.clone());
        let webhooks = in_bridge(ChannelPermission::ManageWebhooks);
        let attach_files = in_bridge(ChannelPermission::AttachFiles);
        let sets_ranks = match settings.lookups() {
            true => runs(&SETRANK),
            false => Need::HypixelKey,
        };
        vec![
            channel(GuildChannel, Area::Channels, guild, "The guild channel is"),
            channel(
                OfficerChannel,
                Area::Channels,
                officer,
                "The officer channel is",
            ),
            Row {
                keys: |key| key == Key::LogChannel,
                starts: &[Start::StatusCard],
                ..channel(
                    LogChannel,
                    Area::Channels,
                    settings.log_channel(),
                    "The log channel is",
                )
            },
            Row {
                keys: |key| key == Key::WaitlistChannel,
                starts: &[Start::SignUp],
                ..channel(Waitlist, Area::Joining, waitlist, "Waitlist is")
            },
            Row {
                keys: |key| key == Key::LinkChannel,
                starts: &[Start::LinkMessage],
                ..channel(LinkMessage, Area::Roles, link, "The link message is")
            },
            Row {
                keys: Key::role_sync,
                starts: &[Start::Resync],
                ..row(
                    RoleSync,
                    Area::Roles,
                    settings.syncs_roles(),
                    roles,
                    "Role sync is",
                )
            },
            Row {
                starts: &[Start::ForgetWebhookRefusals],
                ..row(
                    ChatLook,
                    Area::ChatLook,
                    settings.chat_look() == super::ChatLook::AsPlayer,
                    webhooks,
                    "Posting as the player is",
                )
            },
            row(
                LargeHead,
                Area::ChatLook,
                settings.chat_look() == super::ChatLook::Card
                    && settings.card_head() == super::HeadSize::Large,
                attach_files,
                "The large head is",
            ),
            Row {
                starts: &[Start::ForgetNicknameRefusals, Start::Resync],
                ..row(
                    NicknameSync,
                    Area::Nicknames,
                    settings.sync_nicknames(),
                    nicknames,
                    "Nickname sync is",
                )
            },
            row(
                AutoAccept,
                Area::Joining,
                settings.auto_accept(),
                runs(&ACCEPT),
                "Auto-accept is",
            ),
            Row {
                starts: &[Start::CheckSlots],
                ..row(
                    WaitlistOffers,
                    Area::Joining,
                    waitlist.is_some(),
                    runs(&INVITE),
                    "Waitlist is",
                )
            },
            Row {
                rules: true,
                starts: &[Start::RunRanksAgain],
                ..row(
                    AutoRanks,
                    Area::AutoRanks,
                    settings.auto_ranks(),
                    sets_ranks,
                    "Automatic ranks are",
                )
            },
            row(
                BanKicks,
                Area::Bans,
                !self.bans.all().is_empty(),
                runs(&KICK),
                "Kicking banned players is",
            ),
            row(
                MotdChanges,
                Area::Motd,
                true,
                Need::Game(GamePermission::ModifyMotd),
                "MOTD changes are",
            ),
        ]
    }

    fn met(&self, need: &Need) -> bool {
        match need {
            Need::Post(channel) => channel.is_some_and(|channel| self.access().can_post(channel)),
            Need::Discord(_, held) => held(&self.access()),
            Need::Channels(permission, channels) => channels
                .iter()
                .all(|&channel| self.access().has_in(channel, *permission)),
            Need::Game(permission) => {
                self.guild_refusal().is_none() && self.may_in_game(*permission)
            }
            Need::HypixelKey => self.settings.lookups(),
        }
    }

    // Whether the feature has what it needs. Its guard still checks that it is on.
    pub(super) fn can_run(&self, feature: Feature) -> bool {
        self.rows()
            .iter()
            .find(|row| row.feature == feature)
            .is_some_and(|row| self.met(&row.need))
    }

    pub(super) fn disabled(&self) -> Vec<Disabled> {
        self.rows()
            .into_iter()
            .filter(|row| row.on && !self.met(&row.need))
            .filter_map(|row| {
                Some(Disabled {
                    feature: row.feature,
                    area: row.area,
                    what: row.what,
                    until: self.disabled_until(&row)?,
                    permission: match row.need {
                        Need::Game(permission) if self.guild_refusal().is_none() => {
                            Some(permission)
                        }
                        _ => None,
                    },
                })
            })
            .collect()
    }

    fn disabled_until(&self, row: &Row) -> Option<String> {
        match &row.need {
            Need::Post(Some(channel)) if self.access().deleted(*channel) => {
                Some("because the channel was deleted. Pick a new one.".into())
            }
            Need::Post(channel) => {
                channel.map(|channel| format!("until the bot can view and post in <#{channel}>."))
            }
            Need::Discord(permission, _) => Some(format!("until the bot has {permission}.")),
            Need::Channels(permission, channels) => channels
                .iter()
                .find(|&&channel| !self.access().has_in(channel, *permission))
                .map(|channel| {
                    let instead = match row.feature {
                        Feature::ChatLook => " Chat lines show as cards for now.",
                        _ => "",
                    };
                    let permission = permission.name();
                    format!("until the bot has {permission} in <#{channel}>.{instead}")
                }),
            Need::Game(_) if self.guild_refusal().is_some() => Some(self.until_guild_shown()),
            Need::Game(permission) => Some(format!(
                "until the bridge account's rank has {}.",
                permission.name()
            )),
            Need::HypixelKey => Some("until a Hypixel key is set.".into()),
        }
    }

    // The sentences as the overview and the status card list them.
    pub(super) fn disabled_lines(&self) -> Vec<String> {
        let warning = self.mark(Mark::Warning);
        self.disabled()
            .into_iter()
            // MOTD changes only wait for an officer, unless a scheduled MOTD waits too.
            .filter(|disabled| {
                disabled.feature != Feature::MotdChanges || self.motd.schedule.is_some()
            })
            .map(|disabled| notice(&warning, &format!("{} off", disabled.what), &disabled.until))
            .collect()
    }

    // The game permissions that the features of the page lack, also of a feature that is off.
    pub(super) fn lacked_in_game(&self, area: Area) -> Vec<GamePermission> {
        self.rows()
            .into_iter()
            .filter(|row| row.area == area && !self.met(&row.need))
            .filter_map(|row| match row.need {
                Need::Game(permission) => Some(permission),
                _ => None,
            })
            .collect()
    }

    pub(super) fn able(&self) -> Able {
        Able {
            settings: self.settings.clone(),
            rules: self.auto_ranks.rules.clone(),
            met: self.rows().iter().map(|row| self.met(&row.need)).collect(),
        }
    }

    // A feature starts once it has what it needs, and again when a setting or the rank rules
    // that it runs with change. A granted permission, a new setting, new rules, and a game
    // permission tried again are the same change.
    pub(super) fn start_able(&mut self, before: Able, now: Instant) -> Vec<Action> {
        let mut starts: Vec<Start> = self
            .rows()
            .into_iter()
            .zip(before.met)
            .filter(|(row, met)| {
                (!met && self.met(&row.need))
                    || (row.rules && before.rules != self.auto_ranks.rules)
                    || KEYS.into_iter().any(|key| {
                        (row.keys)(key) && before.settings.get(key) != self.settings.get(key)
                    })
            })
            .flat_map(|(row, _)| row.starts.iter().copied())
            .collect();
        starts.sort();
        starts.dedup();
        starts
            .into_iter()
            .flat_map(|start| self.start(start, &before.settings, now))
            .collect()
    }

    fn start(&mut self, start: Start, before: &Settings, now: Instant) -> Vec<Action> {
        match start {
            Start::StatusCard if self.settings.log_channel().is_some() => {
                vec![Action::alert(AlertKind::BridgeStatus, self.status_card())]
            }
            Start::SignUp if self.waitlist_sign_up() != self.settings.waitlist_channel() => {
                let actions = self.move_standing::<Waitlist>(now);
                self.read_slots(now);
                actions
            }
            Start::LinkMessage => self.start_standing::<LinkMessage>(now),
            Start::ForgetWebhookRefusals => {
                let bridge = [
                    self.settings.guild_channel(),
                    self.settings.officer_channel(),
                ];
                for channel in bridge.into_iter().flatten() {
                    self.forget_webhook_refusal(channel);
                }
                vec![]
            }
            // Without Manage Nicknames, Discord refused every rename, so the refusals say
            // nothing.
            Start::ForgetNicknameRefusals => {
                self.forget_nickname_refusals();
                vec![]
            }
            Start::Resync => self.resync(before),
            Start::CheckSlots => {
                self.check_slots(now);
                vec![]
            }
            Start::RunRanksAgain => {
                self.run_ranks_again();
                vec![]
            }
            Start::StatusCard | Start::SignUp => vec![],
        }
    }

    // The disabled features whose lines show under the setting's row.
    pub(super) fn disabled_of(&self, key: Key) -> Vec<Disabled> {
        self.disabled()
            .into_iter()
            .filter(|disabled| disabled.feature.setting() == Some(key))
            .collect()
    }

    // The lines of the page's disabled features that no setting's row shows, such as those of a
    // feature of the whole page or of a row that an officer does not see, for under the heading.
    pub(super) fn disabled_on_top(
        &self,
        panel: NonZeroU64,
        area: Area,
        shown: &[Feature],
    ) -> Option<Block> {
        let disabled: Vec<Disabled> = self
            .disabled()
            .into_iter()
            .filter(|disabled| disabled.area == area && !shown.contains(&disabled.feature))
            .collect();
        if disabled.is_empty() {
            return None;
        }
        Some(disabled_block(
            panel,
            area,
            &disabled,
            &self.mark(Mark::Warning),
        ))
    }
}

// The lines of the setting's disabled features, under its row.
pub(super) fn disabled_under(
    panel: NonZeroU64,
    key: Key,
    disabled: &[Disabled],
    warning: &str,
) -> Block {
    disabled_block(panel, key.page(), disabled, warning)
}

// A problem that starts with the warning mark and puts its first words in bold. A page shows it
// as a quote, and the overview with ↳ under its heading.
pub(super) fn notice(warning: &str, bold: &str, rest: &str) -> String {
    format!("{warning} **{bold}** {rest}")
}

// The page, the member card, and the alert about a banned player's join say who can grant a
// permission in the game. The overview leaves it out to stay short.
pub(super) const WHO_GRANTS_IT: &str = "The Guild Master can add it to that rank, or a member with Change ranks can move the bridge account to a rank that has it.";
pub(super) const WHO_GRANTS_THEM: &str = "The Guild Master can add them to that rank, or a member with Change ranks can move the bridge account to a rank that has them.";

// The lines on the page, each a quote with what is off in bold, beside a "Check again" button
// while one of them needs a permission in the game.
fn disabled_block(panel: NonZeroU64, area: Area, disabled: &[Disabled], warning: &str) -> Block {
    let text = disabled
        .iter()
        .map(|disabled| {
            let line = notice(warning, &format!("{} off", disabled.what), &disabled.until);
            match disabled.permission {
                Some(_) => format!("> {line} {WHO_GRANTS_IT}"),
                None => format!("> {line}"),
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    if disabled
        .iter()
        .any(|disabled| disabled.permission.is_some())
    {
        let check = button(
            panel,
            Control::CheckAgain(area),
            "Check again",
            Style::Secondary,
        );
        Block::Section {
            text,
            button: check,
        }
    } else {
        Block::Text(text)
    }
}
