use std::num::NonZeroU64;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::panel_pages::Area;
use super::setting_controls::{Form, short_form};
use super::setting_fields::{field, on_button};
use super::setting_spec::Spec;
pub use super::setting_spec::describe;
use super::setting_value::SettingKind;
pub use super::setting_value::SettingValue;
use super::{Chat, ChatStyle, LinkEncoder, LoginNotices, in_game};
use crate::config::Source;

pub const DEFAULT_PREFIX: &str = "!";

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

        #[derive(Clone)]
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

            pub(super) fn spec(self) -> Spec {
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

const LIMITS: &str = "### Daily limits\nHow many times one officer can do each per day.";
const APPROVALS: &str = "### Approval requests\nNeeds a second officer's OK.";

settings! {
    GuildChannel guild_channel with_guild_channel: Channel(Option<NonZeroU64>) = None,
        "discord.guild_channel", "guild channel", Channels, None,
        field(
            "Guild channel",
            "Guild chat shows here, and messages here go to the game.",
            "Guild channel",
        );
    OfficerChannel officer_channel with_officer_channel: Channel(Option<NonZeroU64>) = None,
        "discord.officer_channel", "officer channel", Channels, None,
        field(
            "Officer channel",
            "Officer chat shows here, and messages here go to the game.",
            "Officer channel",
        );
    LogChannel log_channel with_log_channel: Channel(Option<NonZeroU64>) = None,
        "discord.log_channel", "log channel", BridgeTopic, None,
        field("Log", "Alerts and audit entries show here.", "Log channel");
    NotificationChannel notification_channel with_notification_channel: ChannelOrGuild(Option<NonZeroU64>) = None,
        "guild_notifications.channel", "guild notifications channel", Channels, None,
        field(
            "Guild notifications",
            "Joins, leaves, and rank changes show here.",
            "Same as guild channel",
        );
    OfficerRoles officer_roles with_officer_roles: Roles(Vec<NonZeroU64>) -> &[NonZeroU64] = Vec::new(),
        "discord.officer_roles", "officer roles", Access, None,
        field("Officer roles", "Can moderate and see officer chat.", "Officer roles");
    AdminRoles admin_roles with_admin_roles: Roles(Vec<NonZeroU64>) -> &[NonZeroU64] = Vec::new(),
        "discord.admin_roles", "admin roles", Access, None,
        field("Admin roles", "Can also change settings.", "Admin roles");
    // The roles and the nicknames of role sync are each off without their setting.
    VerifiedRole verified_role with_verified_role: Role(Option<NonZeroU64>) = None,
        "discord.verified_role", "verified role", Roles, None,
        field("Verified role", "Every linked member gets it.", "Verified role");
    GuildMemberRoles guild_member_roles with_guild_member_roles: Roles(Vec<NonZeroU64>) -> &[NonZeroU64] = Vec::new(),
        "discord.guild_member_roles", "guild member roles", Roles, None,
        field(
            "Guild member roles",
            "Linked members in the guild always have them.",
            "Guild member roles",
        );
    // Given once on joining the guild or linking, so a member can take one off for good.
    JoinRoles join_roles with_join_roles: Roles(Vec<NonZeroU64>) -> &[NonZeroU64] = Vec::new(),
        "discord.join_roles", "join roles", Roles, None,
        field("Join roles", "Given once on joining the guild, taken on leaving.", "Join roles");
    RankRoles rank_roles with_rank_roles: Ranks(Vec<(String, NonZeroU64)>) -> &[(String, NonZeroU64)] = Vec::new(),
        "discord.rank_roles", "rank roles", RankRoles, None,
        field("Rank roles", "", "").without_line();
    SyncNicknames sync_nicknames with_sync_nicknames: Flag(bool) = false,
        "discord.sync_nicknames", "nickname sync", Nicknames, None,
        on_button(
            "Nickname sync",
            "Sets each linked member's nickname to their Minecraft name.",
        );
    // Nickname sync leaves the nickname of a member with one of these roles alone.
    NicknameExemptRoles nickname_exempt_roles with_nickname_exempt_roles: Roles(Vec<NonZeroU64>) -> &[NonZeroU64] = Vec::new(),
        "discord.nickname_exempt_roles", "nickname exempt roles", Nicknames, None,
        field(
            "Exceptions",
            "Members with these roles keep their own nickname.",
            "Roles that keep their nickname",
        );
    // Links guild members whose Hypixel profile names their Discord account.
    AutoLink auto_link with_auto_link: Flag(bool) = true,
        "discord.auto_link", "auto-link", Roles, None,
        on_button(
            "Auto-link",
            "Links members whose Hypixel profile names their Discord account.",
        );
    Prefix command_prefix with_command_prefix: Prefix(String) -> &str = DEFAULT_PREFIX.into(),
        "commands.prefix", "command prefix", Messages,
        short_form("Command prefix", "1 to 5 characters, no spaces", 5),
        on_button("Command prefix", "Goes before a command in chat.");
    FilteredWords filtered_words with_filtered_words: Words(Vec<String>) -> &[String] = Vec::new(),
        "relay.filtered_words", "filtered words", Messages,
        Some(Form {
            title: "Filtered words",
            label: "One word or phrase per line",
            long: true,
            max_length: 4000,
        }),
        on_button("Filtered words", "The game never sees these words.");
    ChatStyle chat_style with_chat_style: Style(ChatStyle) = ChatStyle::Embed,
        "relay.chat_style", "chat style", Messages, None,
        field("Chat style", "How game chat looks on Discord.", "Pick one");
    LinkEncoder link_encoder with_link_encoder: Links(LinkEncoder) = LinkEncoder::Pridge,
        "relay.link_encoder", "link format", Messages, None,
        field("Links", "How Discord links look in the game.", "Pick one");
    LoginNotices login_notices with_login_notices: Logins(LoginNotices) = LoginNotices::Latest,
        "guild_notifications.logins", "login notices", Notifications, None,
        field(
            "Logins",
            "Latest only replaces a player's notice from the last hour.",
            "Pick one",
        );
    // Accepts join requests from linked players who are not banned.
    AutoAccept auto_accept with_auto_accept: Flag(bool) = false,
        "joining.auto_accept", "auto-accept", Joining, None,
        on_button(
            "Auto-accept",
            "Accepts join requests from linked players who aren't banned.",
        );
    // The SkyBlock level that auto-accept asks for. 0 asks for none.
    MinLevel min_level with_min_level: Level(u16) = 0,
        "joining.min_level", "minimum SkyBlock level", Joining,
        short_form("Minimum SkyBlock level", "Level for auto-accept, 0 for none", 3),
        on_button(
            "Minimum level",
            "Auto-accept takes only players at this SkyBlock level or higher.",
        );
    // Sends the welcome message in guild chat when a player joins the guild.
    Welcome welcome with_welcome: Flag(bool) = false,
        "joining.welcome", "welcome message", Joining, None,
        on_button("Welcome", "Greets each new member in guild chat.");
    WelcomeTemplate welcome_template with_welcome_template: Template(String) -> &str = "Welcome to the guild, {player}!".into(),
        "joining.welcome_template", "welcome template", Joining,
        Some(Form {
            title: "Welcome message",
            label: "{player} becomes the player's name",
            long: true,
            max_length: in_game::line_room(Chat::Guild) as u16,
        }),
        field("Welcome message", "{value}", "Change message");
    // The waitlist is open while it has a channel for its sign-up message.
    WaitlistChannel waitlist_channel with_waitlist_channel: Channel(Option<NonZeroU64>) = None,
        "joining.waitlist_channel", "waitlist channel", Joining, None,
        field("Waitlist", "The sign-up message goes in this channel.", "Closed");
    // The longest inactivity notice that a member can set.
    MaxInactivity max_inactivity with_max_inactivity: Duration(Duration) = Duration::from_secs(30 * 86_400),
        "inactivity.max_duration", "longest inactivity notice", Members,
        short_form("Longest inactivity notice", "Duration, such as 30d or 2 weeks", 32),
        on_button(
            "Longest inactivity notice",
            "How long a member can be away with /inactivity.",
        );
    // Each officer's kicks, mutes, and bans in 24 hours, or None for no limit.
    KickLimit kick_limit with_kick_limit: Limit(Option<u16>) = Some(10),
        "limits.kicks", "kick limit", Limits,
        short_form("Kick limit", "Kicks a day for each officer, or off", 5),
        on_button("Kicks", "").in_group(LIMITS);
    MuteLimit mute_limit with_mute_limit: Limit(Option<u16>) = Some(20),
        "limits.mutes", "mute limit", Limits,
        short_form("Mute limit", "Mutes a day for each officer, or off", 5),
        on_button("Mutes", "").in_group(LIMITS);
    BanLimit ban_limit with_ban_limit: Limit(Option<u16>) = Some(5),
        "limits.bans", "ban limit", Limits,
        short_form("Ban limit", "Bans a day for each officer, or off", 5),
        on_button("Bans", "").in_group(LIMITS);
    // Whether an officer's kick, ban, or demotion waits for a second officer.
    KickApproval kick_approval with_kick_approval: Flag(bool) = false,
        "approval.kick", "approval of kicks", Limits, None,
        on_button("Kicks", "").in_group(APPROVALS);
    BanApproval ban_approval with_ban_approval: Flag(bool) = false,
        "approval.ban", "approval of bans", Limits, None,
        on_button("Bans", "").in_group(APPROVALS);
    DemoteApproval demote_approval with_demote_approval: Flag(bool) = false,
        "approval.demote", "approval of demotions", Limits, None,
        on_button("Demotions", "").in_group(APPROVALS);
    // The stay conditions of the purge: at most this many days since the member was last seen,
    // at least this much guild experience in the last 7 days, and the days that a new member is
    // never on the list.
    PurgeLastSeen last_seen_days with_last_seen_days: Condition(Option<u32>) = None,
        "purge.last_seen_days", "last seen condition", Purge,
        short_form("Last seen condition", "Most days since last seen, or off", 10),
        on_button(
            "Last seen within",
            "Members stay if they were seen in this many days.",
        );
    PurgeExperience min_experience with_min_experience: Experience(Option<u32>) = None,
        "purge.min_experience", "guild experience condition", Purge,
        short_form("Guild experience condition", "Least guild experience in 7 days, or off", 10),
        on_button(
            "Guild experience in 7 days",
            "Members stay with at least this much.",
        );
    PurgeNewMembers new_member_days with_new_member_days: Condition(Option<u32>) = None,
        "purge.new_member_days", "new member protection", Purge,
        short_form("New member protection", "Days that a new member is protected, or off", 10),
        on_button(
            "New members safe for",
            "Members who joined this recently are never on the list.",
        );
    ProtectedRanks protected_ranks with_protected_ranks: RankList(Vec<String>) -> &[String] = Vec::new(),
        "purge.protected_ranks", "protected ranks", Purge, None,
        field("Protected ranks", "Green ones are never on the list.", "");
    // Promotes members once a day by the confirmed rank rules.
    AutoRanks auto_ranks with_auto_ranks: Flag(bool) = false,
        "auto_ranks.enabled", "automatic ranks", AutoRanks, None,
        on_button(
            "Automatic ranks",
            "Once a day, moves members up to the highest rank whose conditions they meet.",
        );
    HypixelStatus hypixel_status with_hypixel_status: Flag(bool) = true,
        "hypixel_news.status", "Hypixel status news", News, None,
        on_button("Hypixel status", "Posts Hypixel outages and fixes.");
    SkyBlockUpdates skyblock_updates with_skyblock_updates: Flag(bool) = true,
        "hypixel_news.skyblock_updates", "SkyBlock update news", News, None,
        on_button("SkyBlock updates", "Posts each new SkyBlock version.");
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

    pub fn set_source(&mut self, key: Key, source: Source) {
        self.sources.retain(|(other, _)| *other != key);
        self.sources.push((key, source));
    }

    // The variable that sets this setting, which the panel then cannot change.
    pub fn locked(&self, key: Key) -> Option<&str> {
        let source = self.sources.iter().find(|(other, _)| *other == key);
        match source.map(|(_, source)| source) {
            Some(Source::Env { var } | Source::SecretFile { var, .. }) => Some(var),
            Some(Source::Default | Source::Discord) | None => None,
        }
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
