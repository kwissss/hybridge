use std::num::NonZeroU64;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::panel_pages::Area;
use super::setting_controls::{Form, short_form};
use super::setting_fields::{Field, field};
use super::setting_value::SettingKind;
pub use super::setting_value::SettingValue;
use super::{Chat, Core, LinkEncoder, LoginNotices, in_game};
use crate::config::Source;

pub const DEFAULT_PREFIX: &str = "!";

// What a setting is apart from its value: its name in the variables and the store, its label
// in the audit entries, the page that shows and resets it, and its field there.
struct Spec {
    name: &'static str,
    label: &'static str,
    page: Area,
    form: Option<Form>,
    field: Field,
}

// One entry gives a setting its key, its member and kind in Settings, the name of its test
// builder, the view that its getter gives of a list or a text, its default, and its spec.
macro_rules! settings {
    ($(
        $key:ident $member:ident $builder:ident: $kind:ident($type:ty) $(-> &$shown:ty)? = $default:expr,
            $name:literal, $label:literal, $page:ident, $form:expr, $field:expr;
    )*) => {
        // The settings that /config changes.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum Key {
            $($key,)*
        }

        pub const KEYS: [Key; [$(Key::$key),*].len()] = [$(Key::$key),*];

        pub struct Settings {
            $($member: $type,)*
            // Where each panel setting came from. A variable locks its setting in the panel.
            sources: Vec<(Key, Source)>,
            // Lookups need the admin's Hypixel API key.
            lookups: bool,
            // The wall clock at the start, for the times in the change history.
            wall_start: SystemTime,
        }

        impl Default for Settings {
            // Every panel setting at its default, and nothing else known yet.
            fn default() -> Self {
                Settings {
                    $($member: $default,)*
                    sources: Vec::new(),
                    lookups: false,
                    wall_start: UNIX_EPOCH,
                }
            }
        }

        impl Settings {
            $(getter!($member: $type $(, &$shown)?);)*

            pub fn get(&self, key: Key) -> SettingValue {
                match key {
                    $(Key::$key => SettingValue::$kind(self.$member.clone()),)*
                }
            }

            pub fn set(&mut self, key: Key, value: SettingValue) {
                match (key, value) {
                    $((Key::$key, SettingValue::$kind(value)) => self.$member = value,)*
                    (key, value) => unreachable!("{value:?} is not a value of {key:?}"),
                }
            }
        }

        impl Key {
            pub fn default_value(self) -> SettingValue {
                match self {
                    $(Key::$key => SettingValue::$kind($default),)*
                }
            }

            pub fn kind(self) -> SettingKind {
                match self {
                    $(Key::$key => SettingKind::$kind,)*
                }
            }

            fn spec(self) -> Spec {
                match self {
                    $(Key::$key => Spec {
                        name: $name,
                        label: $label,
                        page: Area::$page,
                        form: $form,
                        field: $field,
                    },)*
                }
            }
        }

        #[cfg(test)]
        builders!($($member $builder: $type),*);
    };
}

macro_rules! getter {
    ($member:ident: $type:ty) => {
        pub fn $member(&self) -> $type {
            self.$member
        }
    };
    ($member:ident: $type:ty, &$shown:ty) => {
        pub fn $member(&self) -> &$shown {
            &self.$member
        }
    };
}

// The fields are private, so that the core changes a setting only through set. Tests build
// their settings with these.
#[cfg(test)]
macro_rules! builders {
    ($($member:ident $builder:ident: $type:ty),*) => {
        #[expect(dead_code, reason = "the tests need no builder for some settings")]
        impl Settings {
            $(pub(super) fn $builder(mut self, value: $type) -> Self {
                self.$member = value;
                self
            })*
        }
    };
}

const LIMITS: &str = "### Daily limits\nEach officer can kick, mute, and ban this often in 24 hours. Admins have no limit.";
const APPROVALS: &str = "### Approval requests\nAn officer's action waits in the officer channel until another officer or an admin approves it. Admins need no approval.";

fn posting_place(settings: &Settings) -> String {
    match (settings.notification_channel(), settings.guild_channel()) {
        (Some(own), _) => format!("in <#{own}>, set under Channels"),
        (None, Some(guild)) => format!("in the guild channel <#{guild}>"),
        (None, None) => "but no guild channel is set, so nothing is posted".into(),
    }
}

settings! {
    GuildChannel guild_channel with_guild_channel: Channel(Option<NonZeroU64>) = None,
        "discord.guild_channel", "guild chat channel", Channels, None,
        field("Guild chat", "the relay needs it", "Guild chat channel");
    OfficerChannel officer_channel with_officer_channel: Channel(Option<NonZeroU64>) = None,
        "discord.officer_channel", "officer chat channel", Channels, None,
        field(
            "Officer chat",
            "without it, officer chat is not relayed",
            "Officer chat channel",
        );
    LogChannel log_channel with_log_channel: Channel(Option<NonZeroU64>) = None,
        "discord.log_channel", "log channel", Channels, None,
        field("Log", "alerts and audit entries", "Log channel");
    NotificationChannel notification_channel with_notification_channel: ChannelOrGuild(Option<NonZeroU64>) = None,
        "guild_notifications.channel", "guild notifications channel", Channels, None,
        field(
            "Guild notifications",
            "empty means the guild chat channel",
            "Same as guild chat",
        );
    OfficerRoles officer_roles with_officer_roles: Roles(Vec<NonZeroU64>) -> &[NonZeroU64] = Vec::new(),
        "discord.officer_roles", "officer roles", Access, None,
        field("Officer roles", "officer chat and moderation", "Officer roles");
    AdminRoles admin_roles with_admin_roles: Roles(Vec<NonZeroU64>) -> &[NonZeroU64] = Vec::new(),
        "discord.admin_roles", "admin roles", Access, None,
        field("Admin roles", "admin commands and this panel", "Admin roles");
    // The roles and the nicknames of role sync are each off without their setting.
    VerifiedRole verified_role with_verified_role: Role(Option<NonZeroU64>) = None,
        "discord.verified_role", "verified role", Roles, None,
        field("Verified role", "every linked member", "Verified role");
    GuildMemberRoles guild_member_roles with_guild_member_roles: Roles(Vec<NonZeroU64>) -> &[NonZeroU64] = Vec::new(),
        "discord.guild_member_roles", "guild member roles", Roles, None,
        field(
            "Guild member roles",
            "linked members in the guild, given back if removed",
            "Guild member roles",
        );
    // Given once on joining the guild or linking, so a member can take one off for good.
    JoinRoles join_roles with_join_roles: Roles(Vec<NonZeroU64>) -> &[NonZeroU64] = Vec::new(),
        "discord.join_roles", "join roles", Roles, None,
        field(
            "Join roles",
            "given once to linked members who join the guild, and taken when they leave",
            "Join roles",
        );
    RankRoles rank_roles with_rank_roles: Ranks(Vec<(String, NonZeroU64)>) -> &[(String, NonZeroU64)] = Vec::new(),
        "discord.rank_roles", "rank roles", Roles, None,
        field("Rank roles", "one role for each guild rank", "");
    SyncNicknames sync_nicknames with_sync_nicknames: Flag(bool) = false,
        "discord.sync_nicknames", "nickname sync", Roles, None,
        field("Nickname sync", "nicknames become Minecraft names", "Nicknames");
    // Links guild members whose Hypixel profile names their Discord account.
    AutoLink auto_link with_auto_link: Flag(bool) = true,
        "discord.auto_link", "auto-link", Roles, None,
        field(
            "Auto-link",
            "links guild members whose Hypixel profile names their Discord account, with the Hypixel API key",
            "Auto-link",
        );
    Prefix command_prefix with_command_prefix: Prefix(String) -> &str = DEFAULT_PREFIX.into(),
        "commands.prefix", "command prefix", Relay,
        short_form("Command prefix", "Prefix for commands in the game", 5),
        field("Command prefix {value}", "for commands in the game", "Change prefix");
    LinkEncoder link_encoder with_link_encoder: Links(LinkEncoder) = LinkEncoder::Pridge,
        "relay.link_encoder", "link format", Relay, None,
        field("Links", "how Discord links appear in the game", "Pick one");
    FilteredWords filtered_words with_filtered_words: Words(Vec<String>) -> &[String] = Vec::new(),
        "relay.filtered_words", "filtered words", Relay,
        Some(Form {
            title: "Filtered words",
            label: "One word or phrase per line",
            long: true,
            max_length: 4000,
        }),
        field(
            "Filtered words · {value}",
            "hidden here, only you see them in the form",
            "Edit filtered words",
        );
    Notifications notifications with_notifications: Flag(bool) = true,
        "guild_notifications.enabled", "guild notifications posts", Notifications, None,
        field("Posting", "", "Posting").noted(posting_place);
    LoginNotices login_notices with_login_notices: Logins(LoginNotices) = LoginNotices::Latest,
        "guild_notifications.logins", "login notices", Notifications, None,
        field(
            "Logins · {value}",
            "latest only deletes a player's notice from the last hour when the next comes",
            "Pick one",
        );
    // Accepts join requests from linked players who are not banned.
    AutoAccept auto_accept with_auto_accept: Flag(bool) = false,
        "joining.auto_accept", "auto-accept", Joining, None,
        field(
            "Auto-accept",
            "accepts join requests from linked players who are not banned",
            "Auto-accept",
        );
    // The SkyBlock level that auto-accept asks for. 0 asks for none.
    MinLevel min_level with_min_level: Level(u16) = 0,
        "joining.min_level", "minimum SkyBlock level", Joining,
        short_form("Minimum SkyBlock level", "Level for auto-accept, 0 for none", 3),
        field(
            "Minimum SkyBlock level · {value}",
            "for auto-accept, checked with the Hypixel API",
            "Change level",
        );
    // The waitlist is open while it has a channel for its sign-up message.
    WaitlistChannel waitlist_channel with_waitlist_channel: Channel(Option<NonZeroU64>) = None,
        "joining.waitlist_channel", "waitlist channel", Joining, None,
        field(
            "Waitlist",
            "the sign-up message goes into this channel. Clear the menu to close the waitlist",
            "Waitlist sign-up channel",
        );
    // Sends the welcome message in guild chat when a player joins the guild.
    Welcome welcome with_welcome: Flag(bool) = false,
        "joining.welcome", "welcome message", Joining, None,
        field(
            "Welcome message",
            "greets each player who joins the guild, in guild chat",
            "Welcome",
        );
    WelcomeTemplate welcome_template with_welcome_template: Template(String) -> &str = "Welcome to the guild, {player}!".into(),
        "joining.welcome_template", "welcome template", Joining,
        Some(Form {
            title: "Welcome message",
            label: "{player} becomes the player's name",
            long: true,
            max_length: in_game::line_room(Chat::Guild) as u16,
        }),
        field("Welcome template", "{value}", "Change message");
    // The longest inactivity notice that a member can set.
    MaxInactivity max_inactivity with_max_inactivity: Duration(Duration) = Duration::from_secs(30 * 86_400),
        "inactivity.max_duration", "longest inactivity notice", Members,
        short_form("Longest inactivity notice", "Duration, such as 30d or 2 weeks", 32),
        field(
            "Longest inactivity notice · {value}",
            "members cannot set a longer one with /inactivity",
            "Change duration",
        );
    // Each officer's kicks, mutes, and bans in 24 hours, or None for no limit.
    KickLimit kick_limit with_kick_limit: Limit(Option<u16>) = Some(10),
        "limits.kicks", "kick limit", Access,
        short_form("Kick limit", "Kicks a day for each officer, or off", 5),
        field("Kicks · {value}", "with /kick", "Change kicks").in_group(LIMITS);
    MuteLimit mute_limit with_mute_limit: Limit(Option<u16>) = Some(20),
        "limits.mutes", "mute limit", Access,
        short_form("Mute limit", "Mutes a day for each officer, or off", 5),
        field("Mutes · {value}", "with /mute", "Change mutes").in_group(LIMITS);
    BanLimit ban_limit with_ban_limit: Limit(Option<u16>) = Some(5),
        "limits.bans", "ban limit", Access,
        short_form("Ban limit", "Bans a day for each officer, or off", 5),
        field("Bans · {value}", "with /ban and the Bans page", "Change bans").in_group(LIMITS);
    // Whether an officer's kick, ban, or demotion waits for a second officer.
    KickApproval kick_approval with_kick_approval: Flag(bool) = false,
        "approval.kick", "approval of kicks", Access, None,
        field("Kicks", "with /kick", "Kicks").in_group(APPROVALS);
    BanApproval ban_approval with_ban_approval: Flag(bool) = false,
        "approval.ban", "approval of bans", Access, None,
        field("Bans", "with /ban and the Bans page", "Bans").in_group(APPROVALS);
    DemoteApproval demote_approval with_demote_approval: Flag(bool) = false,
        "approval.demote", "approval of demotions", Access, None,
        field("Demotions", "with /demote", "Demotions").in_group(APPROVALS);
    // The stay conditions of the purge: at most this many days since the member was last seen,
    // at least this much guild experience in the last 7 days, and the days that a new member is
    // never on the list.
    PurgeLastSeen last_seen_days with_last_seen_days: Condition(Option<u32>) = None,
        "purge.last_seen_days", "last seen condition", Purge,
        short_form("Last seen condition", "Most days since last seen, or off", 10),
        field(
            "Last seen · {value}",
            "members not seen in the game for more days fail",
            "Change days",
        );
    PurgeExperience min_experience with_min_experience: Experience(Option<u32>) = None,
        "purge.min_experience", "guild experience condition", Purge,
        short_form("Guild experience condition", "Least guild experience in 7 days, or off", 10),
        field(
            "Guild experience · {value}",
            "members with less guild experience in 7 days fail",
            "Change amount",
        );
    PurgeNewMembers new_member_days with_new_member_days: Condition(Option<u32>) = None,
        "purge.new_member_days", "new member protection", Purge,
        short_form("New member protection", "Days that a new member is protected, or off", 10),
        field(
            "New members · {value}",
            "members who joined fewer days ago are never on the list",
            "Change days",
        );
    ProtectedRanks protected_ranks with_protected_ranks: RankList(Vec<String>) -> &[String] = Vec::new(),
        "purge.protected_ranks", "protected ranks", Purge, None,
        field(
            "Protected ranks · {value}",
            "press a rank to protect it or to end its protection",
            "",
        );
    // Promotes members once a day by the confirmed rank rules.
    AutoRanks auto_ranks with_auto_ranks: Flag(bool) = false,
        "auto_ranks.enabled", "automatic ranks", AutoRanks, None,
        field(
            "Automatic ranks",
            "promotes members once a day by the confirmed rules below",
            "Automatic ranks",
        );
}

impl Settings {
    pub fn new(
        lookups: bool,
        wall_start: SystemTime,
        values: &[(Key, SettingValue, Source)],
    ) -> Self {
        let mut settings = Settings {
            lookups,
            wall_start,
            ..Settings::default()
        };
        for (key, value, source) in values {
            settings.set(*key, value.clone());
            settings.sources.push((*key, source.clone()));
        }
        settings
    }

    pub fn lookups(&self) -> bool {
        self.lookups
    }

    pub fn wall_start(&self) -> SystemTime {
        self.wall_start
    }
}

#[cfg(test)]
impl Settings {
    pub(super) fn with_sources(mut self, sources: Vec<(Key, Source)>) -> Self {
        self.sources = sources;
        self
    }

    pub(super) fn with_lookups(mut self, lookups: bool) -> Self {
        self.lookups = lookups;
        self
    }

    pub(super) fn with_wall_start(mut self, wall_start: SystemTime) -> Self {
        self.wall_start = wall_start;
        self
    }
}

impl Key {
    pub fn name(self) -> &'static str {
        self.spec().name
    }

    pub fn from_name(name: &str) -> Option<Key> {
        KEYS.into_iter().find(|key| key.name() == name)
    }

    pub fn label(self) -> &'static str {
        self.spec().label
    }

    pub(super) fn page(self) -> Area {
        self.spec().page
    }

    pub(super) fn field(self) -> Field {
        self.spec().field
    }

    pub(super) fn form(self) -> Option<Form> {
        self.spec().form
    }

    pub fn parse(self, text: &str) -> Result<SettingValue, String> {
        self.kind().parse(text)
    }

    // The value of the store's text, or the default when the text is missing or unreadable.
    pub fn read(self, text: Option<&str>) -> SettingValue {
        text.and_then(|text| self.parse(text).ok())
            .unwrap_or_else(|| self.default_value())
    }

    // The value as the store keeps it, or None for the default.
    pub fn stored(self, value: &SettingValue) -> Option<String> {
        (*value != self.default_value()).then(|| value.encode())
    }

    pub fn role_sync(self) -> bool {
        matches!(
            self,
            Key::VerifiedRole
                | Key::GuildMemberRoles
                | Key::JoinRoles
                | Key::RankRoles
                | Key::SyncNicknames
        )
    }
}

// A value in the store's text as the panel shows it, such as in the change history.
pub fn describe(key: Key, text: Option<&str>) -> String {
    key.read(text).describe()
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
