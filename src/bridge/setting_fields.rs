use std::time::{Duration, UNIX_EPOCH};

use super::purge::StayConditions;
use super::roles::RoleSync;
use super::setting::{DEFAULT_PREFIX, DEFAULT_WELCOME, KEYS, Key, SettingValue};
use super::{LinkEncoder, Settings, WaitlistState};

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
            old_rows: Vec::new(),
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
            pending_approvals: Vec::new(),
            inactivity_notices: Vec::new(),
            max_inactivity: Duration::ZERO,
            kick_limit: None,
            mute_limit: None,
            ban_limit: None,
            kick_approval: false,
            ban_approval: false,
            demote_approval: false,
            join_dates: Vec::new(),
            departures: Vec::new(),
            limit_uses: Vec::new(),
            stay: StayConditions::default(),
            player_names: Vec::new(),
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
            Key::KickApproval => SettingValue::Flag(s.kick_approval),
            Key::BanApproval => SettingValue::Flag(s.ban_approval),
            Key::DemoteApproval => SettingValue::Flag(s.demote_approval),
            Key::PurgeLastSeen => SettingValue::Condition(s.stay.last_seen_days),
            Key::PurgeExperience => SettingValue::Condition(s.stay.min_experience),
            Key::PurgeNewMembers => SettingValue::Condition(s.stay.new_member_days),
            Key::ProtectedRanks => SettingValue::Words(s.stay.protected_ranks.clone()),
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
            (Key::KickApproval, SettingValue::Flag(on)) => s.kick_approval = on,
            (Key::BanApproval, SettingValue::Flag(on)) => s.ban_approval = on,
            (Key::DemoteApproval, SettingValue::Flag(on)) => s.demote_approval = on,
            (Key::PurgeLastSeen, SettingValue::Condition(days)) => s.stay.last_seen_days = days,
            (Key::PurgeExperience, SettingValue::Condition(amount)) => {
                s.stay.min_experience = amount
            }
            (Key::PurgeNewMembers, SettingValue::Condition(days)) => s.stay.new_member_days = days,
            (Key::ProtectedRanks, SettingValue::Words(ranks)) => s.stay.protected_ranks = ranks,
            (key, value) => unreachable!("{value:?} is not a value of {key:?}"),
        }
    }
}
