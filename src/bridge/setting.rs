use std::num::NonZeroU64;

use std::time::{Duration, UNIX_EPOCH};

use super::answer_style::duration;
use super::durations;
use super::roles::RoleSync;
use super::{Core, LinkEncoder, Settings, WaitlistState};
use crate::config::Source;
use crate::config::{RankRoles, Value};

pub const DEFAULT_PREFIX: &str = "!";
const DEFAULT_WELCOME: &str = "Welcome to the guild, {player}!";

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
}

pub const KEYS: [Key; 24] = [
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
            Key::SyncNicknames | Key::AutoAccept | Key::Welcome => SettingValue::Flag(false),
            Key::Notifications | Key::AutoLink => SettingValue::Flag(true),
            Key::Prefix => SettingValue::Prefix(DEFAULT_PREFIX.into()),
            Key::LinkEncoder => SettingValue::Links(LinkEncoder::Pridge),
            Key::FilteredWords => SettingValue::Words(Vec::new()),
            Key::MinLevel => SettingValue::Level(0),
            Key::WelcomeTemplate => SettingValue::Template(DEFAULT_WELCOME.into()),
            Key::MaxInactivity => SettingValue::Duration(Duration::from_secs(30 * 86_400)),
            Key::KickLimit => SettingValue::Limit(Some(10)),
            Key::MuteLimit => SettingValue::Limit(Some(20)),
            Key::BanLimit => SettingValue::Limit(Some(5)),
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
            SettingValue::Limit(None) => "off".into(),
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
            SettingValue::Words(words) => format!("{} words", words.len()),
            SettingValue::Level(0) => "none".into(),
            SettingValue::Level(level) => level.to_string(),
            SettingValue::Duration(length) => duration(*length),
            SettingValue::Limit(Some(most)) => format!("{most} a day"),
            SettingValue::Limit(None) => "off".into(),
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

impl Default for Settings {
    // Every panel setting at its default, and nothing else known yet.
    fn default() -> Self {
        let mut settings = Settings {
            guild_channel: None,
            officer_channel: None,
            notification_channel: None,
            notifications: true,
            log_channel: None,
            link_encoder: LinkEncoder::Pridge,
            filtered_words: Vec::new(),
            command_prefix: DEFAULT_PREFIX.into(),
            officer_roles: Vec::new(),
            admin_roles: Vec::new(),
            sources: Vec::new(),
            lookups: false,
            links: Vec::new(),
            link_notices: Vec::new(),
            link_refusals: Vec::new(),
            auto_link: true,
            roles: RoleSync::default(),
            mutes: Vec::new(),
            wall_start: UNIX_EPOCH,
            history: Vec::new(),
            last_seen: Vec::new(),
            bans: Vec::new(),
            auto_accept: false,
            min_level: 0,
            waitlist_channel: None,
            waitlist: WaitlistState::default(),
            welcome: false,
            welcome_template: DEFAULT_WELCOME.into(),
            motd_schedule: None,
            inactivity_notices: Vec::new(),
            max_inactivity: Duration::ZERO,
            kick_limit: None,
            mute_limit: None,
            ban_limit: None,
            limit_uses: Vec::new(),
            join_dates: Vec::new(),
            departures: Vec::new(),
        };
        for key in KEYS {
            settings.set(key, key.default_value());
        }
        settings
    }
}

impl Settings {
    pub fn get(&self, key: Key) -> SettingValue {
        let s = self;
        match key {
            Key::GuildChannel => SettingValue::Channel(s.guild_channel),
            Key::OfficerChannel => SettingValue::Channel(s.officer_channel),
            Key::LogChannel => SettingValue::Channel(s.log_channel),
            Key::NotificationChannel => SettingValue::Channel(s.notification_channel),
            Key::OfficerRoles => SettingValue::Roles(s.officer_roles.clone()),
            Key::AdminRoles => SettingValue::Roles(s.admin_roles.clone()),
            Key::VerifiedRole => SettingValue::Role(s.roles.verified),
            Key::GuildMemberRole => SettingValue::Role(s.roles.guild_member),
            Key::RankRoles => SettingValue::Ranks(s.roles.ranks.clone()),
            Key::SyncNicknames => SettingValue::Flag(s.roles.nicknames),
            Key::AutoLink => SettingValue::Flag(s.auto_link),
            Key::Prefix => SettingValue::Prefix(s.command_prefix.clone()),
            Key::LinkEncoder => SettingValue::Links(s.link_encoder),
            Key::FilteredWords => SettingValue::Words(s.filtered_words.clone()),
            Key::Notifications => SettingValue::Flag(s.notifications),
            Key::AutoAccept => SettingValue::Flag(s.auto_accept),
            Key::MinLevel => SettingValue::Level(s.min_level),
            Key::WaitlistChannel => SettingValue::Channel(s.waitlist_channel),
            Key::Welcome => SettingValue::Flag(s.welcome),
            Key::WelcomeTemplate => SettingValue::Template(s.welcome_template.clone()),
            Key::MaxInactivity => SettingValue::Duration(s.max_inactivity),
            Key::KickLimit => SettingValue::Limit(s.kick_limit),
            Key::MuteLimit => SettingValue::Limit(s.mute_limit),
            Key::BanLimit => SettingValue::Limit(s.ban_limit),
        }
    }

    pub fn set(&mut self, key: Key, value: SettingValue) {
        let s = self;
        match (key, value) {
            (Key::GuildChannel, SettingValue::Channel(id)) => s.guild_channel = id,
            (Key::OfficerChannel, SettingValue::Channel(id)) => s.officer_channel = id,
            (Key::LogChannel, SettingValue::Channel(id)) => s.log_channel = id,
            (Key::NotificationChannel, SettingValue::Channel(id)) => s.notification_channel = id,
            (Key::OfficerRoles, SettingValue::Roles(ids)) => s.officer_roles = ids,
            (Key::AdminRoles, SettingValue::Roles(ids)) => s.admin_roles = ids,
            (Key::VerifiedRole, SettingValue::Role(id)) => s.roles.verified = id,
            (Key::GuildMemberRole, SettingValue::Role(id)) => s.roles.guild_member = id,
            (Key::RankRoles, SettingValue::Ranks(ranks)) => s.roles.ranks = ranks,
            (Key::SyncNicknames, SettingValue::Flag(on)) => s.roles.nicknames = on,
            (Key::AutoLink, SettingValue::Flag(on)) => s.auto_link = on,
            (Key::Prefix, SettingValue::Prefix(prefix)) => s.command_prefix = prefix,
            (Key::LinkEncoder, SettingValue::Links(encoder)) => s.link_encoder = encoder,
            (Key::FilteredWords, SettingValue::Words(words)) => s.filtered_words = words,
            (Key::Notifications, SettingValue::Flag(on)) => s.notifications = on,
            (Key::AutoAccept, SettingValue::Flag(on)) => s.auto_accept = on,
            (Key::MinLevel, SettingValue::Level(level)) => s.min_level = level,
            (Key::WaitlistChannel, SettingValue::Channel(id)) => s.waitlist_channel = id,
            (Key::Welcome, SettingValue::Flag(on)) => s.welcome = on,
            (Key::WelcomeTemplate, SettingValue::Template(text)) => s.welcome_template = text,
            (Key::MaxInactivity, SettingValue::Duration(length)) => s.max_inactivity = length,
            (Key::KickLimit, SettingValue::Limit(most)) => s.kick_limit = most,
            (Key::MuteLimit, SettingValue::Limit(most)) => s.mute_limit = most,
            (Key::BanLimit, SettingValue::Limit(most)) => s.ban_limit = most,
            (key, value) => unreachable!("{value:?} is not a value of {key:?}"),
        }
    }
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
