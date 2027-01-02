mod access_page;
mod account_alerts;
mod account_invitations;
mod accounts;
mod action_contents;
mod actions;
mod alert_kinds;
mod alert_role;
mod anniversaries;
mod answer_pages;
mod answer_style;
mod art;
mod asking;
mod audit_entries;
mod auto_rank_checks;
mod auto_rank_moves;
mod auto_rank_old_names;
mod auto_rank_places;
mod auto_rank_preview;
mod auto_ranks;
mod auto_ranks_page;
mod backups;
mod ban_cards;
mod bans;
mod bans_page;
mod bestiary;
mod blank_marks;
mod board_rows;
mod bold;
mod bot_reach;
mod bridge_account;
mod cached;
mod calendar;
mod cards;
mod causes;
mod chat_authors;
mod chat_line;
mod chat_look;
mod chat_posts;
mod chips;
mod closed;
mod coleweight;
mod coleweight_gains;
mod coleweight_rounds;
mod collections;
mod commands;
mod competitions;
mod components;
mod config_change;
mod connection;
mod data_ages;
mod deleted_messages;
mod departures;
mod dice;
mod direct_messages;
mod directory;
mod directory_answers;
mod disabled;
mod discord_access;
mod discord_text;
mod durations;
mod editable_post;
mod eight_ball_answers;
mod emoji_names;
mod emoji_slots;
mod event_routes;
mod event_steps;
mod events;
mod failed_reads;
mod feature_starts;
mod fetch_answers;
mod fetch_queue;
mod fetches;
mod first_listed;
mod forum_feed;
mod full_standings;
mod gains;
mod game_answers;
mod game_permissions;
mod game_text;
mod global_places;
mod grouped_notices;
mod guild_api;
mod guild_commands;
mod guild_data;
mod guild_info;
mod guild_minimums;
mod guild_notifications;
mod guild_question;
mod guild_ranks;
mod guild_reads;
mod head_emojis;
mod head_names;
mod head_places;
mod held_demotions;
mod held_posts;
mod hypixel_answers;
mod hypixel_keys;
mod hypixel_news;
mod in_game;
mod inactivity;
mod invitation_cards;
mod invites;
mod item_list;
mod item_names;
mod item_search;
mod join_card_facts;
mod join_cards;
mod join_checks;
mod join_denials;
mod join_links;
mod joining;
mod joining_page;
mod kept;
mod kept_answers;
mod last_seen;
mod late_answers;
mod left_server;
mod limbo;
mod limits;
mod line_kinds;
mod line_parser;
mod link_codes;
mod link_members_page;
mod link_message;
mod link_notice;
mod link_review;
mod link_suggestions;
mod linked_sign_ups;
mod links;
mod list_announcements;
mod list_lookups;
mod log_entry;
mod login_language;
mod login_notices;
mod lookup_answers;
mod lookups;
mod lost_messages;
mod lost_ranks;
mod market_prices;
mod marks;
mod mayor_heads;
mod member_card;
mod member_card_buttons;
mod member_card_control;
mod member_facts;
mod member_list;
mod member_searches;
mod member_sync;
mod members_page;
mod mentions;
mod message_privacy;
mod message_ref;
mod mining_tree;
mod missed_logins;
mod motd;
mod motd_page;
mod motd_schedule;
mod mute_sync;
mod name_changes;
mod name_pings;
mod named_players;
mod names_in_game;
mod networth;
mod new_members;
mod nicknames_page;
mod notification_texts;
mod notifications_switch;
mod officer_action_gates;
mod officer_actions;
mod officer_answers;
mod officer_replies;
mod online_status;
mod open_panels;
mod other_counts;
mod outage;
mod outbox;
mod outside_refusals;
mod page_view;
mod panel;
mod panel_pages;
mod panel_view;
mod patch_notes;
mod permissions;
mod permissions_page;
mod places;
mod player_api;
mod player_history;
mod player_log;
mod player_records;
mod player_uuid;
mod posts;
mod private_pages;
mod profile_id;
mod profile_links;
mod purge;
mod purge_page;
mod questions;
mod queued_line;
mod rank_demotion_preview;
mod rank_limits;
mod rank_picker;
mod rank_reach;
mod rank_records;
mod rank_rule;
mod rank_run;
mod ranked_name;
mod reactions;
mod refusals;
mod refused_commands;
mod rejections;
mod releases;
mod repeat_endings;
mod repeated_text;
mod request_limits;
mod requester;
mod requirement_lines;
mod role_answers;
mod role_queue;
mod role_records;
mod role_sync_pages;
mod roles;
mod routes;
mod runner;
mod send_queue;
mod server_moves;
mod setting;
mod setting_belongs;
mod setting_choices;
mod setting_controls;
mod setting_fields;
mod setting_macros;
mod setting_spec;
mod setting_value;
mod settings_pages;
mod setup;
mod shown_guild;
mod shown_name;
mod silence_watch;
mod skill_tree;
mod skyblock_calendar;
mod skyblock_election;
mod skyblock_events;
mod staff_summary;
mod standing_post;
mod still_away;
mod stops;
mod suggestions;
mod sync_outcomes;
mod sync_reasons;
mod sync_runs;
mod to_discord;
mod to_game;
mod topic_pages;
mod trace_note;
mod typed_uuids;
mod unhandled;
mod version_notice;
mod waitlist;
mod within_access;
mod writes;

use std::collections::HashMap;
use std::time::Instant;

use accounts::Links;
pub use actions::{AccountState, Action, FormField, Logout, PanelResponse, Relayed, Response};
pub use alert_kinds::{AlertKind, AlertLevel};
use anniversaries::JoinDates;
pub use art::Art;
use auto_ranks::AutoRanks;
use backups::Backups;
use ban_cards::BanCards;
use bans::Bans;
use bestiary::Bestiary;
pub use bestiary::FamilyRow;
use blank_marks::BlankMarks;
use bridge_account::BridgeAccount;
pub use cards::{Card, CardHead};
use cards::{GREEN, RED, YELLOW, notification, small_lines};
pub use cards::{head, head_of_texture, unix};
pub use causes::{Cause, KeyRequest, Person};
use chat_authors::ChatAuthors;
pub use chat_line::Chat;
use chat_line::ChatLine;
pub use chat_look::{ChatColor, ChatLook, HeadSize, PlayerPost};
pub use chat_posts::{AsPlayer, ChatPost, RelayedLines};
use chat_posts::{ChatPosts, NO_RANK_COLOR, RelayLine};
use chips::Chips;
pub use closed::stop_reason;
use coleweight::ColeweightReads;
use coleweight_gains::ColeweightGains;
use coleweight_rounds::ColeweightRounds;
pub use collections::CollectionRow;
use collections::Collections;
use commands::Level;
#[cfg(test)]
pub use commands::all as all_commands;
use commands::coleweight::ColeweightCommands;
use commands::fire_sale::FireSales;
use commands::forge::Forges;
pub use commands::fun::Random;
use commands::mayor::Mayors;
use commands::moderation::Moderation;
use commands::next_rank::NextRanks;
use commands::online::Asked;
use commands::player_commands::PlayerCommands;
use commands::raw::RawLines;
use commands::requirements::RequirementChecks;
pub use commands::{Argument, Definition, Kind, slash as slash_commands};
use competitions::Competitions;
pub use components::{BUTTONS_IN_A_ROW, component_count};
use connection::Connections;
use departures::Departures;
use dice::DiceStats;
use directory::Directory;
use discord_access::DiscordAccess;
pub use discord_access::{BotAccess, ChannelPermission};
pub use events::{
    Attachment, Autocomplete, Button, ButtonKind, ChatText, DiscordMessage, DiscordUser, Event,
    GameMenu, GameMenuItem, Interaction, LinkEncoder, MemberSearch, MentionNames, NameSearch,
    NamedMember, NicknameRead, Press, PressKind, Reply, Side, SlashCommand, VoiceMessage,
};
use fetch_queue::FetchQueue;
#[cfg(test)]
pub use fetches::Source;
pub use fetches::{ApiResponse, Fetch, Fetched, RateLimit};
pub use gains::{GainQuestion, Numbers, Records};
use game_permissions::GameRefusals;
use global_places::GlobalPlaces;
use grouped_notices::GroupedNotices;
use guild_data::GuildData;
use guild_notifications::GuildNotifications;
pub use guild_ranks::{NamedRanks, Rank};
use head_emojis::HeadEmojis;
pub use head_emojis::{HeadArt, HeadEmoji, HeadUpload};
use held_posts::HeldPosts;
pub use hypixel_keys::{ByKey, HypixelKey};
use hypixel_news::HypixelNews;
use inactivity::InactivityNotices;
use invitation_cards::InvitationCards;
use invites::Invites;
use item_list::ItemList;
pub use item_list::NameRow;
use join_cards::JoinCards;
use join_links::JoinLinks;
use joining::Joining;
pub use kept::*;
use last_seen::LastSeen;
use limbo::Limbo;
use limits::LimitUses;
use link_message::LinkMessage;
use link_notice::LinkNotices;
use link_suggestions::ProfileNames;
pub use link_suggestions::{ServerMember, ServerMemberRead};
use list_lookups::ListLookups;
use login_language::LoginLanguage;
pub use login_notices::LoginNotices;
use lookup_answers::LookupCommands;
use lookups::Lookups;
pub use lookups::PLAYER_TTL;
pub use lost_messages::{LostMessage, LostReason};
use market_prices::MarketPrices;
pub use market_prices::{BazaarRow, LowestBinRow};
use marks::Marks;
pub use marks::{Mark, ReactionEmoji};
pub use mayor_heads::Mayor;
use mayor_heads::MayorHeads;
use member_list::MemberList;
use member_searches::MemberSearches;
pub use member_sync::MemberSync;
use mentions::NameCheck;
use message_privacy::MessagePrivacy;
pub use message_ref::{MessageRef, PostOutcome};
use missed_logins::MissedLogins;
use motd::Motd;
use mute_sync::Mutes;
pub use named_players::NamedPlayer;
use networth::Networths;
pub use networth::{CalculatedNetworth, NetworthFailure, NetworthQuestion, NetworthTable};
use notifications_switch::NotificationsSwitch;
use open_panels::Panels;
pub use outage::FailedTry;
pub use panel::{CONFIG, Change};
pub use panel_pages::config_areas;
pub use panel_view::{Block, Panel, PanelButton, Select, Style};
use permissions::Permissions;
pub use permissions::RolePermissions;
pub use player_history::{NetworthTotal, PlayerHistoryEntry, PlayerHistoryNews};
pub use player_log::PlayerLog;
pub use player_records::{PlayerRecord, player_records};
pub use player_uuid::PlayerUuid;
use posts::Posts;
pub use posts::{Post, PostTag};
use private_pages::PrivatePages;
pub use profile_id::ProfileId;
use rank_limits::RankWaits;
use rank_records::RankRecords;
use reactions::Reactions;
pub use reactions::{ReactedEmoji, Reaction, ReactionLineOutcome, ReactionResult, SeenReaction};
use rejections::Rejection;
use releases::Releases;
use requester::{Caller, CommandAnswer, CooldownOwner, Requester};
pub use role_queue::ROLE_QUEUE;
use role_queue::RoleQueue;
use role_records::RoleRecords;
use roles::RoleSync;
use runner::Runner;
pub use send_queue::SEND_INTERVAL;
use send_queue::SendQueue;
pub use setting::{KEYS, Key, SettingValue, Settings};
use setup::LoginReplies;
pub use setup::Recommended;
use shown_guild::ShownGuild;
pub use stops::StopReason;
pub use sync_outcomes::{NicknameResult, RoleResult, SyncOutcome};
pub use trace_note::{SentLine, TraceNote};
use unhandled::Unhandled;
use version_notice::VersionNotice;
use waitlist::Waitlist;

pub struct Core {
    settings: Settings,
    connections: Connections,
    limbo: Limbo,
    login_language: LoginLanguage,
    message_privacy: MessagePrivacy,
    bridge_account: BridgeAccount,
    send_queue: SendQueue,
    chat_posts: ChatPosts,
    chat_authors: ChatAuthors,
    reactions: Reactions,
    // When each one ends, by the command's name.
    cooldowns: HashMap<(CooldownOwner, &'static str), Instant>,
    random: Random,
    runner: Runner,
    raw_lines: RawLines,
    // The members who wait for the `/g online` read in flight, which answers them all.
    online_asked: Vec<Asked>,
    // The members whose /top week waits for the guild data.
    top_week_asked: Vec<Requester>,
    started: Option<Instant>,
    login_replies: LoginReplies,
    recommended_pressed: Vec<Recommended>,
    fetches: FetchQueue,
    lookups: Lookups,
    player_commands: PlayerCommands,
    lookup_commands: LookupCommands,
    next_ranks: NextRanks,
    requirement_checks: RequirementChecks,
    mayors: Mayors,
    forges: Forges,
    fire_sales: FireSales,
    bestiary: ListLookups<Bestiary>,
    collections: ListLookups<Collections>,
    item_list: ListLookups<ItemList>,
    market_prices: MarketPrices,
    networths: Networths,
    coleweight: ColeweightReads,
    coleweight_commands: ColeweightCommands,
    global_places: GlobalPlaces,
    coleweight_rounds: ColeweightRounds,
    coleweight_gains: ColeweightGains,
    competitions: Competitions,
    private_pages: PrivatePages,
    links: Links,
    link_notices: LinkNotices,
    link_message: LinkMessage,
    profile_names: ProfileNames,
    member_searches: MemberSearches,
    member_list: MemberList,
    shown_guild: ShownGuild,
    role_sync: RoleSync,
    role_queue: RoleQueue,
    role_records: RoleRecords,
    mutes: Mutes,
    moderation: Moderation,
    panels: Panels,
    discord_access: DiscordAccess,
    motd: Motd,
    last_seen: LastSeen,
    missed_logins: MissedLogins,
    notifications_switch: NotificationsSwitch,
    directory: Directory,
    name_checks: Vec<NameCheck>,
    dice_stats: DiceStats,
    chips: Chips,
    guild_data: GuildData,
    purge: purge::Purge,
    auto_ranks: AutoRanks,
    rank_records: RankRecords,
    bans: Bans,
    ban_cards: BanCards,
    joining: Joining,
    invites: Invites,
    invitation_cards: InvitationCards,
    join_cards: JoinCards,
    posts: Posts,
    grouped_notices: GroupedNotices,
    waitlist: Waitlist,
    inactivity_notices: InactivityNotices,
    limit_uses: LimitUses,
    permissions: Permissions,
    rank_waits: RankWaits,
    join_dates: JoinDates,
    join_links: JoinLinks,
    departures: Departures,
    notifications: GuildNotifications,
    unhandled: Unhandled,
    news: HypixelNews,
    head_emojis: HeadEmojis,
    held_posts: HeldPosts,
    blank_marks: BlankMarks,
    marks: Marks,
    mayor_heads: MayorHeads,
    // The last write to the database failed.
    writes_failing: bool,
    backups: Backups,
    // The last write to the player history failed.
    player_history_failing: bool,
    version_notice: VersionNotice,
    releases: Releases,
    game_refusals: GameRefusals,
    // The trace facts of the event that the core handles.
    trace: TraceNote,
}

impl Core {
    pub fn new(settings: Settings, kept: Kept, random: Random) -> Self {
        let Kept {
            links,
            link_notices,
            link_message,
            mutes,
            last_seen,
            first_listed,
            downtimes,
            bans,
            ban_cards,
            waitlist,
            motd_schedule,
            inactivity_notices,
            inactivity_graces,
            limit_uses,
            join_dates,
            join_links,
            departures,
            pending_approvals,
            player_names,
            role_permissions,
            given_join_roles,
            waiting_role_removals,
            rank_rules,
            guild_ranks,
            kept_guild,
            last_rank_run,
            rank_holds,
            ranks_adopted,
            given_ranks,
            grace_periods,
            pending_demotions,
            invites,
            skyblock_version,
            last_patch_notes,
            announced_version,
            told_release,
            been_in_guild,
            bridge_server,
            left_server,
            recommended_pressed,
            mark_art,
            head_art,
            dice_stats,
            chips,
            coleweight,
            competitions,
            history,
        } = kept;
        Self {
            links: Links::new(links),
            link_notices: LinkNotices::new(link_notices),
            link_message: LinkMessage::new(link_message),
            profile_names: ProfileNames::default(),
            member_searches: MemberSearches::default(),
            member_list: MemberList::new(guild_ranks, kept_guild),
            shown_guild: ShownGuild::default(),
            role_sync: RoleSync::default(),
            role_queue: RoleQueue::default(),
            role_records: RoleRecords::new(given_join_roles, waiting_role_removals),
            mutes: Mutes::new(mutes),
            panels: Panels::new(history),
            // The variable's server leaves the kept one as it is.
            discord_access: DiscordAccess::new(
                bridge_server.filter(|_| settings.server().is_none()),
                left_server,
            ),
            last_seen: LastSeen::new(last_seen, first_listed, downtimes),
            missed_logins: MissedLogins::default(),
            notifications_switch: NotificationsSwitch::default(),
            directory: Directory::new(player_names),
            name_checks: Vec::new(),
            dice_stats: DiceStats::new(dice_stats),
            chips: Chips::new(chips),
            ban_cards: BanCards::new(ban_cards, &bans),
            bans: Bans::new(bans),
            waitlist: Waitlist::new(waitlist),
            inactivity_notices: InactivityNotices::new(inactivity_notices, inactivity_graces),
            motd: Motd::new(motd_schedule),
            limit_uses: LimitUses::new(limit_uses),
            permissions: Permissions::new(role_permissions),
            rank_waits: RankWaits::default(),
            join_dates: JoinDates::new(join_dates),
            join_links: JoinLinks::new(join_links),
            departures: Departures::new(departures),
            notifications: GuildNotifications::default(),
            moderation: Moderation::new(pending_approvals),
            version_notice: VersionNotice::new(announced_version.as_deref(), settings.version()),
            settings,
            connections: Connections::default(),
            limbo: Limbo::default(),
            login_language: LoginLanguage::default(),
            message_privacy: MessagePrivacy::default(),
            bridge_account: BridgeAccount::new(been_in_guild),
            send_queue: SendQueue::default(),
            chat_posts: ChatPosts::default(),
            chat_authors: ChatAuthors::default(),
            reactions: Reactions::default(),
            cooldowns: HashMap::new(),
            random,
            runner: Runner::default(),
            raw_lines: RawLines::default(),
            online_asked: Vec::new(),
            top_week_asked: Vec::new(),
            started: None,
            login_replies: LoginReplies::default(),
            recommended_pressed,
            fetches: FetchQueue::default(),
            lookups: Lookups::default(),
            player_commands: PlayerCommands::default(),
            lookup_commands: LookupCommands::default(),
            next_ranks: NextRanks::default(),
            requirement_checks: RequirementChecks::default(),
            mayors: Mayors::default(),
            forges: Forges::default(),
            fire_sales: FireSales::default(),
            bestiary: ListLookups::default(),
            collections: ListLookups::default(),
            item_list: ListLookups::default(),
            market_prices: MarketPrices::default(),
            networths: Networths::default(),
            coleweight: ColeweightReads::default(),
            coleweight_commands: ColeweightCommands::default(),
            global_places: GlobalPlaces::new(&coleweight.places),
            coleweight_rounds: ColeweightRounds::new(coleweight.last_round),
            guild_data: GuildData::default(),
            purge: purge::Purge::default(),
            auto_ranks: AutoRanks::new(rank_rules, last_rank_run),
            rank_records: RankRecords::new(
                rank_holds,
                ranks_adopted,
                given_ranks,
                grace_periods,
                pending_demotions,
            ),
            coleweight_gains: ColeweightGains::new(coleweight),
            competitions: Competitions::new(competitions),
            private_pages: PrivatePages::default(),
            joining: Joining::default(),
            invites: Invites::new(invites),
            invitation_cards: InvitationCards::default(),
            join_cards: JoinCards::default(),
            posts: Posts::default(),
            grouped_notices: GroupedNotices::default(),
            unhandled: Unhandled::default(),
            news: HypixelNews::new(skyblock_version, last_patch_notes),
            head_emojis: HeadEmojis::new(head_art),
            held_posts: HeldPosts::default(),
            blank_marks: BlankMarks::default(),
            marks: Marks::new(mark_art),
            mayor_heads: MayorHeads::default(),
            writes_failing: false,
            backups: Backups::default(),
            player_history_failing: false,
            releases: Releases::new(told_release),
            game_refusals: GameRefusals::default(),
            trace: TraceNote::default(),
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
