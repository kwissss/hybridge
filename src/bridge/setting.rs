use std::num::NonZeroU64;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::in_game::GameLine;
use super::panel_pages::Area;
use super::setting_choices::{PickOne, picked};
use super::setting_controls::{Form, short_form};
use super::setting_fields::{field, on_button};
#[cfg(test)]
use super::setting_macros::builders;
use super::setting_macros::{getter, member_value, setting_kind, setting_value, settings};
use super::setting_spec::Spec;
pub use super::setting_spec::describe;
use super::setting_value::SettingKind;
pub use super::setting_value::SettingValue;
use super::version_notice::VERSION;
use super::{Chat, ChatColor, ChatLook, HeadSize, LinkEncoder, LoginNotices, PlayerPost, Rank};
use crate::config::Source;

pub const DEFAULT_PREFIX: &str = "!";

const LIMITS: &str = "### Daily limits\nHow many times one officer can do each per day.";
const SKYBLOCK_EVENTS: &str = "### SkyBlock events\nPosts each one when it starts.";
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
        "discord.log_channel", "log channel", Channels, None,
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
    RankRoles rank_roles with_rank_roles: Ranks(Vec<(Rank, NonZeroU64)>) -> &[(Rank, NonZeroU64)] = Vec::new(),
        "discord.rank_roles", "rank roles", RankRoles, None,
        field("Rank roles", "", "").without_line();
    SyncNicknames sync_nicknames with_sync_nicknames: Flag(bool) = false,
        "discord.sync_nicknames", "nickname sync", Nicknames, None,
        on_button(
            "Nickname sync",
            "Sets each linked member's nickname to their Minecraft name.",
        );
    NicknameExemptRoles nickname_exempt_roles with_nickname_exempt_roles: Roles(Vec<NonZeroU64>) -> &[NonZeroU64] = Vec::new(),
        "discord.nickname_exempt_roles", "nickname exempt roles", Nicknames, None,
        field(
            "Exceptions",
            "members with these roles keep their own nickname.",
            "Roles that keep their nickname",
        );
    AutoLink auto_link with_auto_link: Flag(bool) = true,
        "discord.auto_link", "auto-link", Roles, None,
        on_button(
            "Auto-link",
            "Links members whose Hypixel profile names their Discord account.",
        );
    Prefix command_prefix with_command_prefix: Prefix(String) -> &str = DEFAULT_PREFIX.into(),
        "commands.prefix", "command prefix", Commands,
        short_form("Command prefix", "1 to 5 characters, no spaces", 5),
        on_button("Command prefix", "Goes before a command in chat.");
    GameCommands game_commands with_game_commands: Flag(bool) = true,
        "commands.in_game", "commands in the game", Commands, None,
        on_button(
            "Commands in the game",
            "Answers commands in guild and officer chat. Link codes always work.",
        );
    FunCommands fun_commands with_fun_commands: Flag(bool) = true,
        "commands.fun", "fun commands", Commands, None,
        on_button("Fun commands", "The commands 8ball, coinflip, dice, and pick.");
    SoopyCommands soopy_commands with_soopy_commands: Flag(bool) = false,
        "soopy.enabled", "Soopy commands", Commands, None,
        on_button(
            "Soopy commands",
            "More SkyBlock commands, such as nw. Player names go to soopy.dev.",
        );
    SoopyPrefix soopy_prefix with_soopy_prefix: Prefix(String) -> &str = "-".into(),
        "soopy.prefix", "Soopy prefix", Commands,
        short_form("Soopy prefix", "1 to 5 characters, no spaces", 5),
        on_button("Soopy prefix", "goes before each one in chat.");
    FilteredWords filtered_words with_filtered_words: Words(Vec<String>) -> &[String] = Vec::new(),
        "relay.filtered_words", "filtered words", Messages,
        Some(Form {
            title: "Filtered words",
            label: "One word or phrase per line",
            long: true,
            max_length: 4000,
        }),
        on_button("Filtered words", "The game never sees these words.");
    ChatLook chat_look with_chat_look: Pick(ChatLook) = ChatLook::Card,
        "relay.chat_look", "chat look", ChatLook, None,
        field("Chat look", "How game chat looks on Discord.", "Pick one");
    // The settings of the chat look, each under the looks that it applies to.
    CardHead card_head with_card_head: Pick(HeadSize) = HeadSize::Small,
        "relay.card_head", "card head", ChatLook, None,
        field("Head", "The player's head on the card.", "Pick one");
    EmbedHead embed_head with_embed_head: Flag(bool) = true,
        "relay.embed_head", "embed head", ChatLook, None,
        on_button("Head", "The player's head before the name.");
    PlayerPost player_post with_player_post: Pick(PlayerPost) = PlayerPost::Text,
        "relay.player_post", "player message", ChatLook, None,
        field("Message", "Plain text or a card.", "Pick one");
    ChatTime chat_time with_chat_time: Flag(bool) = false,
        "relay.chat_time", "chat time", ChatLook, None,
        on_button("Time", "When the player sent the message.");
    ChatHypixelRank chat_hypixel_rank with_chat_hypixel_rank: Flag(bool) = false,
        "relay.hypixel_rank", "Hypixel rank in chat", ChatLook, None,
        on_button("Hypixel rank", "Before the name, such as [MVP+].");
    ChatGuildRank chat_guild_rank with_chat_guild_rank: Flag(bool) = true,
        "relay.guild_rank", "guild rank in chat", ChatLook, None,
        on_button("Guild rank", "The tag after the name in guild chat.");
    ChatColor chat_color with_chat_color: Pick(ChatColor) = ChatColor::Rank,
        "relay.chat_color", "chat color", ChatLook, None,
        field("Color", "The color at the side.", "Pick one");
    LinkEncoder link_encoder with_link_encoder: Pick(LinkEncoder) = LinkEncoder::Pridge,
        "relay.link_encoder", "link format", Messages, None,
        field("Links", "How Discord links look in the game.", "Pick one");
    LoginNotices login_notices with_login_notices: Pick(LoginNotices) = LoginNotices::Grouped,
        "guild_notifications.logins", "login notices", Notifications, None,
        field(
            "Logins",
            "Grouped fills one post for up to an hour. Latest only replaces a player's notice from the last hour.",
            "Pick one",
        );
    AutoAccept auto_accept with_auto_accept: Flag(bool) = false,
        "joining.auto_accept", "auto-accept", Joining, None,
        on_button(
            "Auto-accept",
            "Accepts join requests from linked players who aren't banned.",
        );
    // The SkyBlock level that auto-accept and the waitlist ask for. 0 asks for none.
    MinLevel min_level with_min_level: Level(u16) = 0,
        "joining.min_level", "minimum SkyBlock level", Joining,
        short_form("Minimum SkyBlock level", "For auto-accept and the waitlist, 0 for none", 3),
        on_button(
            "Minimum level",
            "only players at this SkyBlock level or higher.",
        )
        .also_for("the waitlist");
    Welcome welcome with_welcome: Flag(bool) = false,
        "joining.welcome", "welcome message", Joining, None,
        on_button("Welcome", "Greets each new member in guild chat.");
    WelcomeTemplate welcome_template with_welcome_template: Template(String) -> &str = "Welcome to the guild, {player}!".into(),
        "joining.welcome_template", "welcome template", Joining,
        Some(Form {
            title: "Welcome message",
            label: "{player} becomes the player's name",
            long: true,
            max_length: GameLine::room(Chat::Guild.chat_prefix()) as u16,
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
    ProtectedRanks protected_ranks with_protected_ranks: RankList(Vec<Rank>) -> &[Rank] = Vec::new(),
        "purge.protected_ranks", "protected ranks", Purge, None,
        field("Protected ranks", "Green ones are never on the list.", "");
    AutoRanks auto_ranks with_auto_ranks: Flag(bool) = false,
        "auto_ranks.enabled", "automatic ranks", AutoRanks, None,
        on_button(
            "Automatic ranks",
            "Once a day, moves members up to the highest rank whose conditions they meet.",
        );
    HypixelStatus hypixel_status with_hypixel_status: Flag(bool) = true,
        "hypixel_news.status", "Hypixel status news", News, None,
        on_button("Hypixel status", "Posts Hypixel outages, fixes, and maintenance.");
    SkyBlockUpdates skyblock_updates with_skyblock_updates: Flag(bool) = true,
        "hypixel_news.skyblock_updates", "SkyBlock update news", News, None,
        on_button("SkyBlock updates", "Posts each new SkyBlock version.");
    NewMayor new_mayor with_new_mayor: Flag(bool) = false,
        "hypixel_news.new_mayor", "new mayor news", News, None,
        on_button("New mayor", "").in_group(SKYBLOCK_EVENTS);
    ElectionOpens election_opens with_election_opens: Flag(bool) = false,
        "hypixel_news.election_opens", "election news", News, None,
        on_button("Election", "").in_group(SKYBLOCK_EVENTS);
    FishingFestival fishing_festival with_fishing_festival: Flag(bool) = false,
        "hypixel_news.fishing_festival", "Fishing Festival news", News, None,
        on_button("Fishing Festival", "").in_group(SKYBLOCK_EVENTS);
    SpookyFestival spooky_festival with_spooky_festival: Flag(bool) = false,
        "hypixel_news.spooky_festival", "Spooky Festival news", News, None,
        on_button("Spooky Festival", "").in_group(SKYBLOCK_EVENTS);
    SeasonOfJerry season_of_jerry with_season_of_jerry: Flag(bool) = false,
        "hypixel_news.season_of_jerry", "Season of Jerry news", News, None,
        on_button("Season of Jerry", "").in_group(SKYBLOCK_EVENTS);
}

// The switch or the pick-one setting that a setting belongs to. The panel draws the setting right
// under it, and the core reads the setting only while it applies.
pub(super) struct Belongs {
    pub(super) switch: Key,
    // Whether the setting applies, which it shows in the panel.
    applies: fn(&Settings, Key) -> bool,
}

impl Key {
    // Nickname exceptions and the minimum level stay shown while their switch is off: nickname
    // sync and auto-accept act as soon as they turn on, so admins set these first. The Soopy
    // prefix does too, because the switch can't turn on while it is the command prefix.
    pub(super) fn belongs(self) -> Option<Belongs> {
        let (switch, applies): (Key, fn(&Settings, Key) -> bool) = match self {
            Key::MinLevel => (Key::AutoAccept, |_, _| true),
            Key::WelcomeTemplate => (Key::Welcome, |s, _| s.welcome()),
            Key::NicknameExemptRoles => (Key::SyncNicknames, |_, _| true),
            Key::SoopyPrefix => (Key::SoopyCommands, |_, _| true),
            Key::CardHead
            | Key::EmbedHead
            | Key::PlayerPost
            | Key::ChatTime
            | Key::ChatHypixelRank
            | Key::ChatGuildRank
            | Key::ChatColor => (Key::ChatLook, |s, key| s.chat_shape().shows(key)),
            _ => return None,
        };
        Some(Belongs { switch, applies })
    }
}

impl Settings {
    pub(super) fn in_use(&self, key: Key) -> bool {
        key.belongs()
            .is_none_or(|belongs| (belongs.applies)(self, key))
    }

    pub fn new(
        lookups: bool,
        wall_start: SystemTime,
        server: Option<NonZeroU64>,
        backups: u32,
        raw_commands: bool,
        values: &[(Key, SettingValue, Source)],
    ) -> Self {
        let mut settings = Settings {
            lookups,
            wall_start,
            server,
            backups,
            raw_commands,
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

    pub fn server(&self) -> Option<NonZeroU64> {
        self.server
    }

    pub(super) fn backups(&self) -> u32 {
        self.backups
    }

    pub(super) fn raw_commands(&self) -> bool {
        self.raw_commands
    }

    pub(super) fn version(&self) -> &'static str {
        self.version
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

    pub(super) fn with_server(mut self, server: Option<NonZeroU64>) -> Self {
        self.server = server;
        self
    }

    pub(super) fn with_wall_start(mut self, wall_start: SystemTime) -> Self {
        self.wall_start = wall_start;
        self
    }

    pub(super) fn with_backups(mut self, backups: u32) -> Self {
        self.backups = backups;
        self
    }

    pub(super) fn with_raw_commands(mut self, raw_commands: bool) -> Self {
        self.raw_commands = raw_commands;
        self
    }

    pub(super) fn with_version(mut self, version: &'static str) -> Self {
        self.version = version;
        self
    }
}
