mod access_page;
mod accounts;
mod action_contents;
mod actions;
mod alert_kinds;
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
mod fetch_queue;
mod fetches;
mod full_standings;
mod game_answers;
mod game_permissions;
mod game_text;
mod global_places;
mod grouped_notices;
mod guild_api;
mod guild_commands;
mod guild_data;
mod guild_info;
mod guild_notifications;
mod guild_ranks;
mod guild_reads;
mod head_emojis;
mod head_names;
mod held_demotions;
mod held_posts;
mod hypixel_answers;
mod hypixel_keys;
mod hypixel_news;
mod in_game;
mod inactivity;
mod invites;
mod item_list;
mod item_names;
mod item_search;
mod join_card_facts;
mod join_cards;
mod join_checks;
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
mod links;
mod list_announcements;
mod list_lookups;
mod login_notices;
mod lookup_answers;
mod lookups;
mod lost_messages;
mod lost_ranks;
mod market_prices;
mod marks;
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
mod motd;
mod motd_page;
mod motd_schedule;
mod mute_sync;
mod name_changes;
mod name_pings;
mod named_players;
mod networth;
mod new_members;
mod nicknames_page;
mod officer_action_gates;
mod officer_actions;
mod officer_replies;
mod online_status;
mod outbox;
mod page_view;
mod panel;
mod panel_pages;
mod panel_view;
mod permissions;
mod permissions_page;
mod player_api;
mod player_log;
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
mod reactions;
mod refused_commands;
mod rejections;
mod repeat_endings;
mod repeated_text;
mod requester;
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

pub use accounts::Link;
use accounts::Links;
pub use actions::{AccountState, Action, FormField, PanelResponse, Relayed, Response};
pub use alert_kinds::{AlertKind, AlertLevel};
pub use anniversaries::JoinDate;
use anniversaries::JoinDates;
pub use art::Art;
use auto_ranks::AutoRanks;
use backups::Backups;
pub use ban_cards::BanCard;
use ban_cards::BanCards;
pub use bans::Ban;
use bans::Bans;
use bestiary::Bestiary;
pub use bestiary::FamilyRow;
use blank_marks::BlankMarks;
use bridge_account::BridgeAccount;
pub use cards::{Card, CardHead};
use cards::{GREEN, RED, YELLOW, alert, notification, small_lines};
pub use cards::{head, unix};
pub use causes::{Cause, KeyRequest, Person};
use chat_authors::ChatAuthors;
pub use chat_line::Chat;
use chat_line::ChatLine;
pub use chat_look::{ChatColor, ChatLook, HeadSize, PlayerPost};
pub use chat_posts::{AsPlayer, ChatPost, RelayedLines};
use chat_posts::{ChatPosts, NO_RANK_COLOR, RelayLine};
pub use chips::ChipAccount;
use chips::Chips;
pub use closed::stop_reason;
use coleweight::ColeweightReads;
use coleweight_gains::ColeweightGains;
pub use coleweight_gains::{
    CheckedPlace, ColeweightChange, ColeweightGain, ColeweightHistory, HISTORY_KEPT, ProfileWeight,
};
use coleweight_rounds::ColeweightRounds;
pub use collections::CollectionRow;
use collections::Collections;
use commands::Level;
#[cfg(test)]
pub use commands::all as all_commands;
pub use commands::approvals::PendingApproval;
use commands::bingo::BingoCommands;
use commands::coleweight::ColeweightCommands;
use commands::commissions::CommissionsCommands;
use commands::fire_sale::FireSales;
use commands::forge::Forges;
pub use commands::fun::Random;
use commands::garden::GardenCommands;
use commands::guild_by_name::GuildByNameCommands;
use commands::guild_of::GuildOfCommands;
use commands::mayor::Mayors;
use commands::moderation::Moderation;
use commands::museum::Museums;
use commands::next_rank::NextRanks;
use commands::nucleus::NucleusCommands;
use commands::online::Asked;
use commands::player_commands::PlayerCommands;
use commands::raw::RawLines;
use commands::seen::SeenCommands;
pub use commands::{Argument, Definition, Kind, slash as slash_commands};
use competitions::Competitions;
pub use competitions::{Competition, CompetitionChange, Stage};
pub use components::{BUTTONS_IN_A_ROW, component_count};
use connection::Connections;
use departures::Departures;
pub use departures::{Departure, Kick};
use dice::DiceStats;
pub use dice::{Dice, DiceCount};
use directory::Directory;
pub use directory::PlayerName;
use discord_access::DiscordAccess;
pub use discord_access::{BotAccess, ChannelPermission};
pub use events::{
    Attachment, Autocomplete, Button, ChatText, DiscordMessage, DiscordUser, Event, GameMenu,
    GameMenuItem, Interaction, LinkEncoder, MemberSearch, MentionNames, NamedMember, NicknameRead,
    Press, PressKind, Reply, Side, SlashCommand, VoiceMessage,
};
use fetch_queue::FetchQueue;
#[cfg(test)]
pub use fetches::Source;
pub use fetches::{ApiResponse, Fetch, Fetched, RateLimit};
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
pub use inactivity::{InactivityGrace, InactivityNotice};
pub use invites::Invite;
use invites::Invites;
use item_list::ItemList;
pub use item_list::NameRow;
use join_cards::JoinCards;
pub use join_links::JoinLink;
use join_links::JoinLinks;
use joining::Joining;
pub use kept::{Kept, Part, RowChanges};
use last_seen::LastSeen;
pub use last_seen::{Downtime, Seen};
use limbo::Limbo;
use limits::LimitUses;
pub use limits::{DailyLimit, LimitUse};
use link_message::LinkMessage;
use link_notice::LinkNotices;
use link_suggestions::ProfileNames;
pub use link_suggestions::{ServerMember, ServerMemberRead};
use list_lookups::ListLookups;
pub use login_notices::LoginNotices;
use lookup_answers::LookupCommands;
use lookups::Lookups;
pub use lost_messages::{LostMessage, LostReason};
use market_prices::MarketPrices;
pub use market_prices::{BazaarRow, LowestBinRow};
use marks::Marks;
pub use marks::{Mark, ReactionEmoji};
use member_list::MemberList;
use member_searches::MemberSearches;
pub use member_sync::MemberSync;
use mentions::NameCheck;
use message_privacy::MessagePrivacy;
pub use message_ref::{MessageRef, PostOutcome};
use motd::Motd;
pub use motd_schedule::MotdSchedule;
pub use mute_sync::Mute;
use mute_sync::Mutes;
pub use named_players::NamedPlayer;
use networth::Networths;
pub use networth::{NetworthFailure, NetworthQuestion, NetworthTable};
use panel::Panels;
pub use panel::{CONFIG, Change};
pub use panel_pages::config_areas;
pub use panel_view::{Block, Panel, PanelButton, Select, Style};
use permissions::Permissions;
pub use permissions::RolePermissions;
pub use player_log::PlayerLog;
pub use player_uuid::PlayerUuid;
use posts::Posts;
pub use posts::{Post, PostTag};
use private_pages::PrivatePages;
pub use profile_id::ProfileId;
use rank_limits::RankWaits;
use rank_records::RankRecords;
pub use rank_records::{GivenRank, GracePeriod, PendingDemotion};
pub use rank_rule::RankRule;
use reactions::Reactions;
pub use reactions::{ReactedEmoji, Reaction, ReactionLineOutcome, ReactionResult, SeenReaction};
use rejections::Rejection;
use requester::{Caller, CommandAnswer, CooldownOwner, Requester};
pub use role_queue::ROLE_QUEUE;
use role_queue::RoleQueue;
use role_records::RoleRecords;
pub use role_records::WaitingRemovals;
use roles::RoleSync;
use runner::Runner;
pub use send_queue::SEND_INTERVAL;
use send_queue::SendQueue;
pub use setting::{KEYS, Key, SettingValue, Settings};
pub use setup::Recommended;
use shown_guild::ShownGuild;
pub use stops::StopReason;
pub use sync_outcomes::{NicknameResult, RoleResult, SyncOutcome};
pub use trace_note::{SentLine, TraceNote};
use unhandled::Unhandled;
use version_notice::VersionNotice;
use waitlist::Waitlist;
pub use waitlist::{Offer, WaitlistState};

pub struct Core {
    settings: Settings,
    connections: Connections,
    limbo: Limbo,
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
    // The reply to a confirmed /logout, which gets the login link too.
    logout_reply: Option<officer_replies::Reply>,
    // The private replies to the presses of Log in, with the time of each press.
    login_replies: Vec<(Requester, Instant)>,
    recommended_pressed: Vec<Recommended>,
    fetches: FetchQueue,
    lookups: Lookups,
    player_commands: PlayerCommands,
    lookup_commands: LookupCommands,
    seen_commands: SeenCommands,
    guild_of_commands: GuildOfCommands,
    commissions_commands: CommissionsCommands,
    nucleus_commands: NucleusCommands,
    guild_by_name_commands: GuildByNameCommands,
    garden_commands: GardenCommands,
    bingo_commands: BingoCommands,
    next_ranks: NextRanks,
    mayors: Mayors,
    forges: Forges,
    fire_sales: FireSales,
    bestiary: ListLookups<Bestiary>,
    collections: ListLookups<Collections>,
    item_list: ListLookups<ItemList>,
    market_prices: MarketPrices,
    museums: Museums,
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
    // The last write to the database failed.
    writes_failing: bool,
    backups: Backups,
    version_notice: VersionNotice,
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
            last_rank_run,
            rank_holds,
            ranks_adopted,
            given_ranks,
            grace_periods,
            pending_demotions,
            invites,
            skyblock_version,
            announced_version,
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
            member_list: MemberList::new(guild_ranks),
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
            last_seen: LastSeen::new(last_seen, downtimes),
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
            logout_reply: None,
            login_replies: Vec::new(),
            recommended_pressed,
            fetches: FetchQueue::default(),
            lookups: Lookups::default(),
            player_commands: PlayerCommands::default(),
            lookup_commands: LookupCommands::default(),
            seen_commands: SeenCommands::default(),
            guild_of_commands: GuildOfCommands::default(),
            commissions_commands: CommissionsCommands::default(),
            nucleus_commands: NucleusCommands::default(),
            guild_by_name_commands: GuildByNameCommands::default(),
            garden_commands: GardenCommands::default(),
            bingo_commands: BingoCommands::default(),
            next_ranks: NextRanks::default(),
            mayors: Mayors::default(),
            forges: Forges::default(),
            fire_sales: FireSales::default(),
            bestiary: ListLookups::default(),
            collections: ListLookups::default(),
            item_list: ListLookups::default(),
            market_prices: MarketPrices::default(),
            museums: Museums::default(),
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
            join_cards: JoinCards::default(),
            posts: Posts::default(),
            grouped_notices: GroupedNotices::default(),
            unhandled: Unhandled::default(),
            news: HypixelNews::new(skyblock_version),
            head_emojis: HeadEmojis::new(head_art),
            held_posts: HeldPosts::default(),
            blank_marks: BlankMarks::default(),
            marks: Marks::new(mark_art),
            writes_failing: false,
            backups: Backups::default(),
            game_refusals: GameRefusals::default(),
            trace: TraceNote::default(),
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
