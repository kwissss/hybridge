use std::num::NonZeroU64;

use std::time::Duration;

use super::answer_style::{duration, thousands};
use super::durations;
use super::{Core, LinkEncoder};
use crate::config::Source;
use crate::config::{RankRoles, Value};

pub const DEFAULT_PREFIX: &str = "!";
pub(super) const DEFAULT_WELCOME: &str = "Welcome to the guild, {player}!";

// The settings that /config changes, by the names that the variables and the store use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key {
    GuildChannel,
    OfficerChannel,
    LogChannel,
    NotificationChannel,
    OfficerRoles,
    AdminRoles,
    VerifiedRole,
    GuildMemberRole,
    RankRoles,
    SyncNicknames,
    AutoLink,
    Prefix,
    LinkEncoder,
    FilteredWords,
    Notifications,
    AutoAccept,
    MinLevel,
    WaitlistChannel,
    Welcome,
    WelcomeTemplate,
    MaxInactivity,
    KickLimit,
    MuteLimit,
    BanLimit,
    KickApproval,
    BanApproval,
    DemoteApproval,
    PurgeLastSeen,
    PurgeExperience,
    PurgeNewMembers,
    ProtectedRanks,
}

pub const KEYS: [Key; 31] = [
    Key::GuildChannel,
    Key::OfficerChannel,
    Key::LogChannel,
    Key::NotificationChannel,
    Key::OfficerRoles,
    Key::AdminRoles,
    Key::VerifiedRole,
    Key::GuildMemberRole,
    Key::RankRoles,
    Key::SyncNicknames,
    Key::AutoLink,
    Key::Prefix,
    Key::LinkEncoder,
    Key::FilteredWords,
    Key::Notifications,
    Key::AutoAccept,
    Key::MinLevel,
    Key::WaitlistChannel,
    Key::Welcome,
    Key::WelcomeTemplate,
    Key::MaxInactivity,
    Key::KickLimit,
    Key::MuteLimit,
    Key::BanLimit,
    Key::KickApproval,
    Key::BanApproval,
    Key::DemoteApproval,
    Key::PurgeLastSeen,
    Key::PurgeExperience,
    Key::PurgeNewMembers,
    Key::ProtectedRanks,
];

impl Key {
    pub fn name(self) -> &'static str {
        match self {
            Key::GuildChannel => "discord.guild_channel",
            Key::OfficerChannel => "discord.officer_channel",
            Key::LogChannel => "discord.log_channel",
            Key::NotificationChannel => "guild_notifications.channel",
            Key::OfficerRoles => "discord.officer_roles",
            Key::AdminRoles => "discord.admin_roles",
            Key::VerifiedRole => "discord.verified_role",
            Key::GuildMemberRole => "discord.guild_member_role",
            Key::RankRoles => "discord.rank_roles",
            Key::SyncNicknames => "discord.sync_nicknames",
            Key::AutoLink => "discord.auto_link",
            Key::Prefix => "commands.prefix",
            Key::LinkEncoder => "relay.link_encoder",
            Key::FilteredWords => "relay.filtered_words",
            Key::Notifications => "guild_notifications.enabled",
            Key::AutoAccept => "joining.auto_accept",
            Key::MinLevel => "joining.min_level",
            Key::WaitlistChannel => "joining.waitlist_channel",
            Key::Welcome => "joining.welcome",
            Key::WelcomeTemplate => "joining.welcome_template",
            Key::MaxInactivity => "inactivity.max_duration",
            Key::KickLimit => "limits.kicks",
            Key::MuteLimit => "limits.mutes",
            Key::BanLimit => "limits.bans",
            Key::KickApproval => "approval.kick",
            Key::BanApproval => "approval.ban",
            Key::DemoteApproval => "approval.demote",
            Key::PurgeLastSeen => "purge.last_seen_days",
            Key::PurgeExperience => "purge.min_experience",
            Key::PurgeNewMembers => "purge.new_member_days",
            Key::ProtectedRanks => "purge.protected_ranks",
        }
    }

    pub fn from_name(name: &str) -> Option<Key> {
        KEYS.into_iter().find(|key| key.name() == name)
    }

    pub fn label(self) -> &'static str {
        match self {
            Key::GuildChannel => "guild chat channel",
            Key::OfficerChannel => "officer chat channel",
            Key::LogChannel => "log channel",
            Key::NotificationChannel => "guild notifications channel",
            Key::OfficerRoles => "officer roles",
            Key::AdminRoles => "admin roles",
            Key::VerifiedRole => "verified role",
            Key::GuildMemberRole => "guild member role",
            Key::RankRoles => "rank roles",
            Key::SyncNicknames => "nickname sync",
            Key::AutoLink => "auto-link",
            Key::Prefix => "command prefix",
            Key::LinkEncoder => "link format",
            Key::FilteredWords => "filtered words",
            Key::Notifications => "guild notifications posts",
            Key::AutoAccept => "auto-accept",
            Key::MinLevel => "minimum SkyBlock level",
            Key::WaitlistChannel => "waitlist channel",
            Key::Welcome => "welcome message",
            Key::WelcomeTemplate => "welcome template",
            Key::MaxInactivity => "longest inactivity notice",
            Key::KickLimit => "kick limit",
            Key::MuteLimit => "mute limit",
            Key::BanLimit => "ban limit",
            Key::KickApproval => "approval of kicks",
            Key::BanApproval => "approval of bans",
            Key::DemoteApproval => "approval of demotions",
            Key::PurgeLastSeen => "last seen condition",
            Key::PurgeExperience => "guild experience condition",
            Key::PurgeNewMembers => "new member protection",
            Key::ProtectedRanks => "protected ranks",
        }
    }

    pub fn default_value(self) -> SettingValue {
        match self {
            Key::GuildChannel
            | Key::OfficerChannel
            | Key::LogChannel
            | Key::NotificationChannel
            | Key::WaitlistChannel => SettingValue::Channel(None),
            Key::OfficerRoles | Key::AdminRoles => SettingValue::Roles(Vec::new()),
            Key::VerifiedRole | Key::GuildMemberRole => SettingValue::Role(None),
            Key::RankRoles => SettingValue::Ranks(Vec::new()),
            Key::SyncNicknames
            | Key::AutoAccept
            | Key::Welcome
            | Key::KickApproval
            | Key::BanApproval
            | Key::DemoteApproval => SettingValue::Flag(false),
            Key::Notifications | Key::AutoLink => SettingValue::Flag(true),
            Key::Prefix => SettingValue::Prefix(DEFAULT_PREFIX.into()),
            Key::LinkEncoder => SettingValue::Links(LinkEncoder::Pridge),
            Key::FilteredWords | Key::ProtectedRanks => SettingValue::Words(Vec::new()),
            Key::MinLevel => SettingValue::Level(0),
            Key::WelcomeTemplate => SettingValue::Template(DEFAULT_WELCOME.into()),
            Key::MaxInactivity => SettingValue::Duration(Duration::from_secs(30 * 86_400)),
            Key::KickLimit => SettingValue::Limit(Some(10)),
            Key::MuteLimit => SettingValue::Limit(Some(20)),
            Key::BanLimit => SettingValue::Limit(Some(5)),
            Key::PurgeLastSeen | Key::PurgeExperience | Key::PurgeNewMembers => {
                SettingValue::Condition(None)
            }
        }
    }

    // The value of the store's text, or the default when the text is missing or unreadable.
    pub fn read(self, text: Option<&str>) -> SettingValue {
        text.and_then(|text| self.decode(text))
            .unwrap_or_else(|| self.default_value())
    }

    // What a variable for this setting must hold, for the error at start.
    pub fn expected(self) -> &'static str {
        match self.default_value() {
            SettingValue::Channel(_) => NonZeroU64::EXPECTED,
            SettingValue::Role(_) => "a Discord role ID",
            SettingValue::Roles(_) => Vec::<NonZeroU64>::EXPECTED,
            SettingValue::Ranks(_) => RankRoles::EXPECTED,
            SettingValue::Flag(_) => bool::EXPECTED,
            SettingValue::Prefix(_) => String::EXPECTED,
            SettingValue::Links(_) => LinkEncoder::EXPECTED,
            SettingValue::Words(_) => Vec::<String>::EXPECTED,
            SettingValue::Level(_) => "a SkyBlock level, such as 100, or 0 for none",
            SettingValue::Template(_) => String::EXPECTED,
            SettingValue::Duration(_) => "a duration, such as 30d or 2 weeks",
            SettingValue::Limit(_) => "a number a day, such as 10, or off",
            SettingValue::Condition(_) => "a whole number above 0, such as 30, or off",
        }
    }

    pub fn decode(self, text: &str) -> Option<SettingValue> {
        Some(match self.default_value() {
            SettingValue::Channel(_) => SettingValue::Channel(Some(NonZeroU64::parse(text)?)),
            SettingValue::Role(_) => SettingValue::Role(Some(NonZeroU64::parse(text)?)),
            SettingValue::Roles(_) => SettingValue::Roles(Vec::parse(text)?),
            SettingValue::Ranks(_) => SettingValue::Ranks(RankRoles::parse(text)?.0),
            SettingValue::Flag(_) => SettingValue::Flag(bool::parse(text)?),
            SettingValue::Prefix(_) => SettingValue::Prefix(String::parse(text)?),
            SettingValue::Links(_) => SettingValue::Links(LinkEncoder::parse(text)?),
            SettingValue::Words(_) => SettingValue::Words(Vec::parse(text)?),
            SettingValue::Level(_) => SettingValue::Level(text.parse().ok()?),
            SettingValue::Template(_) => SettingValue::Template(String::parse(text)?),
            SettingValue::Duration(_) => SettingValue::Duration(durations::parse(text)?),
            SettingValue::Limit(_) => SettingValue::Limit(match text {
                "off" => None,
                number => Some(number.parse().ok()?),
            }),
            SettingValue::Condition(_) => SettingValue::Condition(match text {
                "off" => None,
                number => Some(number.parse().ok().filter(|number| *number > 0)?),
            }),
        })
    }

    // The value as the store keeps it, or None for the default.
    pub fn stored(self, value: &SettingValue) -> Option<String> {
        (*value != self.default_value()).then(|| value.encode())
    }

    pub fn role_sync(self) -> bool {
        matches!(
            self,
            Key::VerifiedRole | Key::GuildMemberRole | Key::RankRoles | Key::SyncNicknames
        )
    }
}

// A setting's value by its kind. Key::default_value gives each key its kind.
#[derive(Debug, Clone, PartialEq)]
pub enum SettingValue {
    Channel(Option<NonZeroU64>),
    Role(Option<NonZeroU64>),
    Roles(Vec<NonZeroU64>),
    Ranks(Vec<(String, NonZeroU64)>),
    Flag(bool),
    Prefix(String),
    Links(LinkEncoder),
    Words(Vec<String>),
    Level(u16),
    // A line for the game, with a placeholder such as {player}.
    Template(String),
    Duration(Duration),
    // None is off.
    Limit(Option<u16>),
    // A stay condition's number of days or guild experience. None is off.
    Condition(Option<u32>),
}

impl SettingValue {
    // As the start log shows the value, the way an admin writes it in a variable.
    pub fn show(&self) -> String {
        let text = match self {
            SettingValue::Roles(ids) => ids
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(", "),
            SettingValue::Words(words) => words.join(", "),
            _ => self.encode(),
        };
        if text.is_empty() { "none".into() } else { text }
    }

    // The text in the store, which Key::decode reads back.
    fn encode(&self) -> String {
        let join = |parts: Vec<String>| parts.join(",");
        match self {
            SettingValue::Channel(id) | SettingValue::Role(id) => {
                id.map(|id| id.to_string()).unwrap_or_default()
            }
            SettingValue::Roles(ids) => join(ids.iter().map(ToString::to_string).collect()),
            SettingValue::Ranks(ranks) => join(
                ranks
                    .iter()
                    .map(|(rank, role)| format!("{rank}={role}"))
                    .collect(),
            ),
            SettingValue::Flag(on) => on.to_string(),
            SettingValue::Prefix(text) | SettingValue::Template(text) => text.clone(),
            SettingValue::Links(LinkEncoder::Pridge) => "pridge".into(),
            SettingValue::Links(LinkEncoder::Placeholder) => "none".into(),
            SettingValue::Words(words) => words.join(","),
            SettingValue::Level(level) => level.to_string(),
            SettingValue::Duration(length) => durations::hypixel(*length),
            SettingValue::Limit(Some(most)) => most.to_string(),
            SettingValue::Limit(None) | SettingValue::Condition(None) => "off".into(),
            SettingValue::Condition(Some(number)) => number.to_string(),
        }
    }

    // The value as the panel, the audit entry, and the change history show it.
    pub fn describe(&self, key: Key) -> String {
        let list = |parts: Vec<String>| {
            if parts.is_empty() {
                "none".into()
            } else {
                parts.join(", ")
            }
        };
        match self {
            SettingValue::Channel(None) if key == Key::NotificationChannel => {
                "the guild chat channel".into()
            }
            SettingValue::Channel(None) | SettingValue::Role(None) => "none".into(),
            SettingValue::Channel(Some(id)) => format!("<#{id}>"),
            SettingValue::Role(Some(id)) => format!("<@&{id}>"),
            SettingValue::Roles(ids) => list(ids.iter().map(|id| format!("<@&{id}>")).collect()),
            SettingValue::Ranks(ranks) => list(
                ranks
                    .iter()
                    .map(|(rank, role)| format!("{rank} <@&{role}>"))
                    .collect(),
            ),
            SettingValue::Flag(on) => if *on { "on" } else { "off" }.into(),
            SettingValue::Prefix(text) | SettingValue::Template(text) => format!("`{text}`"),
            SettingValue::Links(LinkEncoder::Pridge) => "Pridge".into(),
            SettingValue::Links(LinkEncoder::Placeholder) => "[link] and [image]".into(),
            SettingValue::Words(ranks) if key == Key::ProtectedRanks => list(ranks.clone()),
            SettingValue::Words(words) => format!("{} words", words.len()),
            SettingValue::Level(0) => "none".into(),
            SettingValue::Level(level) => level.to_string(),
            SettingValue::Duration(length) => duration(*length),
            SettingValue::Limit(Some(most)) => format!("{most} a day"),
            SettingValue::Limit(None) | SettingValue::Condition(None) => "off".into(),
            SettingValue::Condition(Some(amount)) if key == Key::PurgeExperience => {
                thousands(u64::from(*amount))
            }
            SettingValue::Condition(Some(1)) => "1 day".into(),
            SettingValue::Condition(Some(days)) => format!("{days} days"),
        }
    }
}

// The words of a form, one per line or separated by commas.
pub fn words(text: &str) -> Vec<String> {
    text.split([',', '\n'])
        .map(str::trim)
        .filter(|word| !word.is_empty())
        .map(String::from)
        .collect()
}

// A value in the store's text as the panel shows it, such as in the change history.
pub fn describe(key: Key, text: Option<&str>) -> String {
    key.read(text).describe(key)
}

impl Core {
    // The value in the store's text, or None for the default.
    pub(super) fn value(&self, key: Key) -> Option<String> {
        key.stored(&self.settings.get(key))
    }

    pub(super) fn source(&self, key: Key) -> &Source {
        self.settings
            .sources
            .iter()
            .find(|(source_key, _)| *source_key == key)
            .map_or(&Source::Default, |(_, source)| source)
    }

    pub(super) fn set_source(&mut self, key: Key, source: Source) {
        self.settings
            .sources
            .retain(|(source_key, _)| *source_key != key);
        self.settings.sources.push((key, source));
    }

    // The variable that sets this setting, which the panel then cannot change.
    pub(super) fn locked(&self, key: Key) -> Option<&str> {
        match self.source(key) {
            Source::Env { var } | Source::SecretFile { var, .. } => Some(var),
            Source::Default | Source::Discord => None,
        }
    }
}
