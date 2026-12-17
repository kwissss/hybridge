use std::num::NonZeroU64;

use super::commands::Level;
use super::setting::Key;
use super::{Action, PanelResponse};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Area {
    Overview,
    Channels,
    Access,
    Roles,
    Relay,
    Notifications,
    Hypixel,
    Motd,
    Members,
    Bans,
    Joining,
    Purge,
}

// A page's name in control IDs, who can open it, and its settings.
struct Page {
    name: &'static str,
    level: Level,
    keys: &'static [Key],
}

impl Area {
    // Officers use the guild pages, and only admins see the settings.
    fn page(self) -> Page {
        let (name, level, keys): (_, _, &'static [Key]) = match self {
            Area::Overview => ("overview", Level::Officer, &[]),
            Area::Channels => (
                "channels",
                Level::Admin,
                &[
                    Key::GuildChannel,
                    Key::OfficerChannel,
                    Key::LogChannel,
                    Key::NotificationChannel,
                ],
            ),
            Area::Access => (
                "access",
                Level::Admin,
                &[
                    Key::OfficerRoles,
                    Key::AdminRoles,
                    Key::KickLimit,
                    Key::MuteLimit,
                    Key::BanLimit,
                    Key::KickApproval,
                    Key::BanApproval,
                    Key::DemoteApproval,
                ],
            ),
            Area::Roles => (
                "roles",
                Level::Admin,
                &[
                    Key::VerifiedRole,
                    Key::GuildMemberRole,
                    Key::RankRoles,
                    Key::SyncNicknames,
                    Key::AutoLink,
                ],
            ),
            Area::Relay => (
                "relay",
                Level::Admin,
                &[Key::Prefix, Key::LinkEncoder, Key::FilteredWords],
            ),
            Area::Notifications => ("notifications", Level::Admin, &[Key::Notifications]),
            Area::Hypixel => ("hypixel", Level::Admin, &[]),
            Area::Motd => ("motd", Level::Officer, &[]),
            Area::Members => ("members", Level::Officer, &[Key::MaxInactivity]),
            Area::Bans => ("bans", Level::Officer, &[]),
            Area::Joining => (
                "joining",
                Level::Officer,
                &[Key::AutoAccept, Key::MinLevel, Key::WaitlistChannel],
            ),
            Area::Purge => (
                "purge",
                Level::Admin,
                &[
                    Key::PurgeLastSeen,
                    Key::PurgeExperience,
                    Key::PurgeNewMembers,
                    Key::ProtectedRanks,
                ],
            ),
        };
        Page { name, level, keys }
    }

    pub fn name(self) -> &'static str {
        self.page().name
    }

    fn find(name: &str) -> Option<Area> {
        [
            Area::Overview,
            Area::Channels,
            Area::Access,
            Area::Roles,
            Area::Relay,
            Area::Notifications,
            Area::Hypixel,
            Area::Motd,
            Area::Members,
            Area::Bans,
            Area::Joining,
            Area::Purge,
        ]
        .into_iter()
        .find(|area| area.name() == name)
    }

    pub(super) fn from_name(name: &str) -> Area {
        Area::find(name).unwrap_or(Area::Overview)
    }

    pub(super) fn level(self) -> Level {
        self.page().level
    }

    pub fn keys(self) -> &'static [Key] {
        self.page().keys
    }
}

// A control of a settings panel. Discord sends it back as cfg:{panel}:{verb}:{argument}.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Control {
    Area(Area),
    Reset(Area),
    Form(Key),
    Text(Key),
    Set(Key),
    Toggle(Key),
    Rank(String),
    // A control of a guild page, which the page reads, such as cfg:{panel}:motd:edit.
    Page(Area, String),
}

impl Control {
    pub(super) fn id(&self, panel: NonZeroU64) -> String {
        let (verb, argument) = match self {
            Control::Area(area) => ("area", area.name()),
            Control::Reset(area) => ("reset", area.name()),
            Control::Form(key) => ("form", key.name()),
            Control::Text(key) => ("text", key.name()),
            Control::Set(key) => ("set", key.name()),
            Control::Toggle(key) => ("toggle", key.name()),
            Control::Rank(rank) => ("rank", rank.as_str()),
            Control::Page(area, argument) => (area.name(), argument.as_str()),
        };
        format!("cfg:{panel}:{verb}:{argument}")
    }

    pub(super) fn parse(id: &str) -> Option<(NonZeroU64, Control)> {
        let (panel, rest) = id.strip_prefix("cfg:")?.split_once(':')?;
        let (verb, argument) = rest.split_once(':')?;
        let key = || Key::from_name(argument);
        let control = match verb {
            "area" => Control::Area(Area::from_name(argument)),
            "reset" => Control::Reset(Area::from_name(argument)),
            "form" => Control::Form(key()?),
            "text" => Control::Text(key()?),
            "set" => Control::Set(key()?),
            "toggle" => Control::Toggle(key()?),
            "rank" => Control::Rank(argument.into()),
            page => Control::Page(Area::find(page)?, argument.into()),
        };
        Some((panel.parse().ok()?, control))
    }

    // A page's own controls need the page's level, and a setting needs an admin.
    pub(super) fn level(&self) -> Level {
        match self {
            Control::Area(area) | Control::Page(area, _) => area.level(),
            _ => Level::Admin,
        }
    }
}

// What a page's control answers.
pub(super) enum Answer {
    // The redrawn page, and these actions after it.
    Redraw(Vec<Action>),
    Form(PanelResponse),
    Refusal(String),
    // The control's own reply, such as a private one that waits for a lookup.
    Reply(Vec<Action>),
}
