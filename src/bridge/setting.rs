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
use super::{
    ByKey, Chat, ChatColor, ChatLook, HeadSize, LinkEncoder, LoginNotices, PlayerPost, Rank,
};
use crate::config::Source;

mod from_host;
#[cfg(test)]
mod test_builders;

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
    AlertRole alert_role with_alert_role: Role(Option<NonZeroU64>) = None,
        "discord.alert_role", "alert role", BridgeTopic, None,
        field(
            "Alert role",
            "Pinged in the log channel when somebody must act. In the role's settings on Discord, turn on \"Allow anyone to @mention this role\".",
            "Alert role",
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
    LinkChannel link_channel with_link_channel: Channel(Option<NonZeroU64>) = None,
        "discord.link_channel", "link channel", Roles, None,
        field(
            "Link channel",
            "The message for linking an account goes in this channel.",
            "Link channel",
        );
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
    AutoLink auto_link with_auto_link: Flag(bool) = false,
        "discord.auto_link", "auto-link", Roles, None,
        on_button(
            "Auto-link",
            "Links a player whose Hypixel profile names their Discord account, when they join the guild or press Join on a competition.",
        );
    Prefix command_prefix with_command_prefix: Prefix(String) -> &str = DEFAULT_PREFIX.into(),
        "commands.prefix", "command prefix", Commands,
        short_form("Command prefix", "One of ! ? . - + $ % & = * _ ~ >", 1),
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
    EightBallAnswers eight_ball_answers with_eight_ball_answers: Answers(Vec<String>) -> &[String] = Vec::new(),
        "commands.8ball_answers", "8ball answers", Commands,
        Some(Form {
            title: "8ball answers",
            label: "One answer per line, such as: not today",
            long: true,
            max_length: 4000,
        }),
        on_button("8ball answers", "they join the 12 standard ones.");
    AuctionPrices auction_prices with_auction_prices: Flag(bool) = true,
        "commands.auction_prices", "auction prices", Commands, None,
        on_button("Auction prices", "The command ah. Its prices come from lowestbins.");
    Networth networth with_networth: Flag(bool) = true,
        "commands.networth", "networth", Commands, None,
        on_button("Networth", "The command nw. Its prices come from SkyHelper.");
    Coleweight coleweight with_coleweight: Flag(bool) = true,
        "coleweight.enabled", "Coleweight", Commands, None,
        on_button(
            "Coleweight",
            "The command cw, join requests, and rank places. The numbers come from ninjune.dev.",
        );
    ColeweightLeaderboards coleweight_leaderboards with_coleweight_leaderboards: Flag(bool) = false,
        "coleweight.leaderboards", "Coleweight leaderboards", Commands, None,
        on_button(
            "Coleweight leaderboards",
            "cw top, cw week, cw month, and competitions.",
        );
    Chips chips with_chips: Flag(bool) = false,
        "chips.enabled", "chips", Chips, None,
        on_button("Chips", "Play money for bets. It is worth nothing in SkyBlock.");
    ChipsPerHour chips_per_hour with_chips_per_hour: Experience(Option<u32>) = Some(100),
        "chips.per_hour", "chips per hour", Chips,
        short_form("Chips per hour", "Chips for an hour online, or off", 10),
        on_button("Chips per hour", "each member gets these for an hour online.");
    DailyChips daily_chips with_daily_chips: Experience(Option<u32>) = Some(250),
        "chips.daily", "daily chips", Chips,
        short_form("Daily chips", "Chips once a day, or off", 10),
        on_button("Daily chips", "the command daily gives these, and more for days in a row.");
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
    Reactions reactions with_reactions: Flag(bool) = true,
        "relay.reactions", "reactions", Messages, None,
        on_button("Reactions", "Players see in the game who reacts to them on Discord.");
    MinecraftNames minecraft_names with_minecraft_names: Flag(bool) = false,
        "relay.minecraft_names", "Minecraft names in the game", Messages, None,
        on_button(
            "Minecraft names in the game",
            "Shows linked members by their Minecraft name.",
        );
    OnlyLinked only_linked with_only_linked: Flag(bool) = false,
        "relay.only_linked", "only linked members write", Messages, None,
        on_button(
            "Only linked members write",
            "Members without a linked Minecraft account can't write in the game.",
        );
    LoginNotices login_notices with_login_notices: Pick(LoginNotices) = LoginNotices::Grouped,
        "guild_notifications.logins", "login notices", Notifications, None,
        field(
            "Logins",
            "Grouped fills one post for up to an hour.",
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
    MaxColeweightPlace max_coleweight_place with_max_coleweight_place: Experience(Option<u32>) = None,
        "joining.max_coleweight_place", "minimum Coleweight place", Joining,
        short_form("Minimum Coleweight place", "Coleweight top (100 = top 100), or off", 10),
        on_button(
            "Minimum Coleweight place",
            "only players at this Coleweight place or better.",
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
        short_form("Last seen condition", "Maximum days since last seen, or off", 10),
        on_button(
            "Last seen within",
            "Members stay if they were seen in this many days.",
        );
    PurgeExperience min_experience with_min_experience: Experience(Option<u32>) = None,
        "purge.min_experience", "guild experience condition", Purge,
        short_form("Guild experience condition", "Minimum guild experience in 7 days, or off", 10),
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
            "Once a day, moves members up by their days in the guild and their Coleweight place.",
        );
    DemoteLostPlace demote_lost_place with_demote_lost_place: Flag(bool) = false,
        "auto_ranks.demote_lost_place", "demotions for a lost place", AutoRanks, None,
        on_button("Demote for a lost place", "After a week below their rank's Coleweight place.");
    HypixelStatus hypixel_status with_hypixel_status: Flag(bool) = true,
        "hypixel_news.status", "Hypixel status news", News, None,
        on_button("Hypixel status", "Posts Hypixel outages, fixes, and maintenance.");
    SkyBlockUpdates skyblock_updates with_skyblock_updates: Flag(bool) = true,
        "hypixel_news.skyblock_updates", "SkyBlock update news", News, None,
        on_button("SkyBlock updates", "Posts each new SkyBlock version.");
    PatchNotes patch_notes with_patch_notes: Flag(bool) = true,
        "hypixel_news.patch_notes", "patch notes news", News, None,
        on_button("Patch notes", "Posts new SkyBlock patch notes from the Hypixel forum.");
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
