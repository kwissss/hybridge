use std::num::NonZeroU64;

use super::setting::Key;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Area {
    Overview,
    Channels,
    Access,
    Roles,
    Relay,
    Notifications,
    Hypixel,
}

impl Area {
    pub fn name(self) -> &'static str {
        match self {
            Area::Overview => "overview",
            Area::Channels => "channels",
            Area::Access => "access",
            Area::Roles => "roles",
            Area::Relay => "relay",
            Area::Notifications => "notifications",
            Area::Hypixel => "hypixel",
        }
    }

    pub(super) fn from_name(name: &str) -> Area {
        [
            Area::Channels,
            Area::Access,
            Area::Roles,
            Area::Relay,
            Area::Notifications,
            Area::Hypixel,
        ]
        .into_iter()
        .find(|area| area.name() == name)
        .unwrap_or(Area::Overview)
    }

    pub fn keys(self) -> &'static [Key] {
        match self {
            Area::Channels => &[
                Key::GuildChannel,
                Key::OfficerChannel,
                Key::LogChannel,
                Key::NotificationChannel,
            ],
            Area::Access => &[Key::OfficerRoles, Key::AdminRoles],
            Area::Roles => &[
                Key::VerifiedRole,
                Key::GuildMemberRole,
                Key::RankRoles,
                Key::SyncNicknames,
                Key::AutoLink,
            ],
            Area::Relay => &[Key::Prefix, Key::LinkEncoder, Key::FilteredWords],
            Area::Notifications => &[Key::Notifications],
            Area::Overview | Area::Hypixel => &[],
        }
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
            _ => return None,
        };
        Some((panel.parse().ok()?, control))
    }
}
