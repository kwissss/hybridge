mod access_page;
mod accounts;
mod action_contents;
mod alert_kinds;
mod anniversaries;
mod answer_style;
mod art;
mod audit_entries;
mod auto_link;
mod auto_rank_levels;
mod auto_rank_moves;
mod auto_rank_places;
mod auto_rank_preview;
mod auto_ranks;
mod auto_ranks_page;
mod backups;
mod ban_cards;
mod bans;
mod bans_page;
mod blank_marks;
mod bot_reach;
mod bridge_account;
mod cached;
mod calendar;
mod cards;
mod chat_authors;
mod chat_line;
mod chat_look;
mod chat_posts;
mod closed;
mod coleweight;
mod coleweight_gains;
mod coleweight_rounds;
mod commands;
mod competitions;
mod components;
mod config_change;
mod connection;
mod deleted_messages;
mod departures;
mod dice;
mod directory;
mod directory_answers;
mod disabled;
mod discord_access;
mod discord_text;
mod durations;
mod emoji_slots;
mod event_routes;
mod events;
mod fetch_queue;
mod full_standings;
mod game_answers;
mod game_permissions;
mod game_text;
mod global_places;
mod grouped_notices;
mod guild_api;
mod guild_data;
mod guild_info;
mod guild_notifications;
mod guild_ranks;
mod guild_reads;
mod head_emojis;
mod head_names;
mod held_posts;
mod hypixel_answers;
mod hypixel_news;
mod in_game;
mod inactivity;
mod invites;
mod item_names;
mod item_search;
mod join_cards;
mod join_checks;
mod joining;
mod joining_page;
mod kept;
mod last_seen;
mod late_answers;
mod left_server;
mod limits;
mod line_kinds;
mod link_codes;
mod link_members_page;
mod link_notice;
mod link_review;
mod link_suggestions;
mod links;
mod list_announcements;
mod login_notices;
mod lookup_answers;
mod lookups;
mod lost_messages;
mod lost_ranks;
mod market_prices;
mod marks;
mod member_answers;
mod member_card;
mod member_card_control;
mod member_facts;
mod member_list;
mod member_searches;
mod member_sync;
mod members_page;
mod message_ref;
mod motd;
mod motd_page;
mod motd_schedule;
mod mute_sync;
mod name_changes;
mod name_pings;
mod new_members;
mod nicknames_page;
mod officer_action_gates;
mod officer_actions;
mod officer_replies;
mod outbox;
mod page_view;
mod panel;
mod panel_pages;
mod panel_view;
mod permissions;
mod permissions_page;
mod player_uuid;
mod posts;
mod profile_links;
mod purge;
mod purge_page;
mod rank_demotion_preview;
mod rank_limits;
mod rank_picker;
mod rank_reach;
mod rank_records;
mod rank_rule;
mod refused_commands;
mod rejections;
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
mod shared_searches;
mod shown_guild;
mod shown_name;
mod silence_watch;
mod skyblock_calendar;
mod skyblock_election;
mod skyblock_events;
mod soopy;
mod staff_summary;
mod stops;
mod suggestions;
mod sync_reasons;
mod sync_runs;
mod to_discord;
mod to_game;
mod topic_pages;
mod trace_note;
mod unhandled;
mod version_notice;
mod waitlist;
mod within_access;
mod writes;

use std::collections::HashMap;
use std::time::{Duration, Instant};

pub use accounts::Link;
use accounts::Links;
pub use alert_kinds::{AlertKind, AlertLevel};
pub use anniversaries::JoinDate;
use anniversaries::JoinDates;
pub use art::Art;
use auto_link::AutoLinks;
pub use auto_link::Refusal;
pub use auto_rank_levels::SkyBlockLevel;
use auto_ranks::AutoRanks;
use backups::Backups;
pub use ban_cards::BanCard;
use ban_cards::BanCards;
pub use bans::Ban;
use bans::Bans;
use blank_marks::BlankMarks;
use bridge_account::BridgeAccount;
pub use cards::{Card, CardHead};
use cards::{GREEN, RED, YELLOW, alert, notification, small_lines};
pub use cards::{head, unix};
use chat_authors::ChatAuthors;
pub use chat_line::Chat;
use chat_line::ChatLine;
pub use chat_look::{ChatColor, ChatLook, HeadSize, PlayerPost};
pub use chat_posts::{AsPlayer, ChatPost, RelayedLines};
use chat_posts::{ChatPosts, NO_RANK_COLOR, RelayLine};
pub use closed::stop_reason;
use coleweight::ColeweightReads;
use coleweight_gains::ColeweightGains;
pub use coleweight_gains::{
    CheckedPlace, ColeweightChange, ColeweightGain, ColeweightHistory, HISTORY_KEPT, ProfileWeight,
};
use coleweight_rounds::ColeweightRounds;
use commands::Level;
#[cfg(test)]
pub use commands::all as all_commands;
pub use commands::approvals::PendingApproval;
use commands::coleweight::ColeweightCommands;
pub use commands::fun::Random;
use commands::mayor::Mayors;
use commands::moderation::Moderation;
use commands::next_rank::NextRanks;
use commands::online::Asked;
use commands::raw::RawLines;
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
    AccountState, Action, Attachment, Autocomplete, Button, ChatText, DiscordMessage, DiscordUser,
    Event, FormField, Interaction, LinkEncoder, MemberSearch, MentionNames, NamedMember,
    NicknameRead, NicknameResult, PanelResponse, Press, PressKind, Relayed, Reply, Response,
    RoleResult, Side, SlashCommand, SyncOutcome,
};
use fetch_queue::FetchQueue;
#[cfg(test)]
pub use fetch_queue::Source;
pub use fetch_queue::{ApiResponse, Fetch, Fetched, RateLimit};
use full_standings::FullStandings;
use game_permissions::GameRefusals;
use global_places::GlobalPlaces;
use grouped_notices::GroupedNotices;
pub use guild_data::ExperienceDay;
use guild_data::GuildData;
use guild_notifications::GuildNotifications;
pub use guild_ranks::Rank;
use head_emojis::HeadEmojis;
pub use head_emojis::{HeadArt, HeadEmoji, HeadUpload};
use held_posts::HeldPosts;
use hypixel_news::HypixelNews;
use inactivity::InactivityNotices;
pub use inactivity::{InactivityGrace, InactivityNotice};
pub use invites::Invite;
use invites::Invites;
use join_cards::JoinCards;
use joining::Joining;
pub use kept::{Kept, Part, RowChanges};
use last_seen::LastSeen;
pub use last_seen::{Downtime, Seen};
use limits::LimitUses;
pub use limits::{DailyLimit, LimitUse};
use link_suggestions::ProfileNames;
pub use link_suggestions::{ServerMember, ServerMemberRead};
pub use login_notices::LoginNotices;
use lookup_answers::LookupCommands;
use lookups::Lookups;
pub use lost_messages::{LostMessage, LostReason};
use market_prices::MarketPrices;
pub use market_prices::{BazaarRow, LowestBinRow, NameRow};
use marks::Marks;
pub use marks::{Mark, ReactionEmoji};
use member_list::MemberList;
use member_searches::MemberSearches;
pub use member_sync::MemberSync;
pub use message_ref::MessageRef;
use motd::Motd;
pub use motd_schedule::MotdSchedule;
use mute_sync::Mutes;
use panel::Panels;
pub use panel::{CONFIG, Change};
pub use panel_pages::config_areas;
pub use panel_view::{Block, Panel, PanelButton, Select, Style};
use permissions::Permissions;
pub use permissions::RolePermissions;
pub use player_uuid::PlayerUuid;
use posts::Posts;
pub use posts::{Post, PostTag};
use rank_limits::RankWaits;
use rank_records::RankRecords;
pub use rank_records::{GivenRank, GracePeriod, PendingDemotion};
pub use rank_rule::RankRule;
use rejections::Rejection;
use requester::{Caller, CommandAnswer, CooldownOwner, Requester};
pub use role_queue::ROLE_QUEUE;
use role_queue::RoleQueue;
use role_records::RoleRecords;
pub use role_records::WaitingRemovals;
use roles::RoleSync;
use runner::Runner;
use send_queue::SendQueue;
pub use setting::{KEYS, Key, SettingValue, Settings};
pub use setting_controls::same_prefixes;
pub use setup::Recommended;
use shared_searches::SharedSearches;
use shown_guild::ShownGuild;
use soopy::Soopy;
pub use stops::StopReason;
pub use trace_note::{SentLine, TraceNote};
use unhandled::Unhandled;
use version_notice::VersionNotice;
use waitlist::Waitlist;
pub use waitlist::{Offer, WaitlistState};

// Hypixel publishes no rate limit. Measured live for a VIP+ account: commands go through 0.25 s
// apart and are refused at about 8 in a second, and about 10 chat lines in 2.5 s are refused as
// spam, while 20 chat lines 0.5 s apart all went through.
pub const SEND_INTERVAL: Duration = Duration::from_millis(500);

pub struct Core {
    settings: Settings,
    connections: Connections,
    bridge_account: BridgeAccount,
    send_queue: SendQueue,
    chat_posts: ChatPosts,
    chat_authors: ChatAuthors,
    // When each one ends, by the command's name, or by soopy for all the Soopy commands.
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
    lookup_commands: LookupCommands,
    next_ranks: NextRanks,
    mayors: Mayors,
    soopy: Soopy,
    market_prices: MarketPrices,
    coleweight: ColeweightReads,
    coleweight_commands: ColeweightCommands,
    global_places: GlobalPlaces,
    coleweight_rounds: ColeweightRounds,
    coleweight_gains: ColeweightGains,
    competitions: Competitions,
    full_standings: FullStandings,
    links: Links,
    auto_links: AutoLinks,
    profile_names: ProfileNames,
    member_searches: MemberSearches,
    shared_searches: SharedSearches,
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
    dice_stats: DiceStats,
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
            link_refusals,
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
            departures,
            pending_approvals,
            player_names,
            role_permissions,
            given_join_roles,
            waiting_role_removals,
            rank_rules,
            last_rank_run,
            skyblock_levels,
            rank_holds,
            ranks_adopted,
            given_ranks,
            grace_periods,
            pending_demotions,
            last_guild_data_read,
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
            coleweight,
            competitions,
            history,
        } = kept;
        Self {
            links: Links::new(links),
            auto_links: AutoLinks::new(link_notices, link_refusals),
            profile_names: ProfileNames::default(),
            member_searches: MemberSearches::default(),
            shared_searches: SharedSearches::default(),
            member_list: MemberList::default(),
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
            dice_stats: DiceStats::new(dice_stats),
            ban_cards: BanCards::new(ban_cards, &bans),
            bans: Bans::new(bans),
            waitlist: Waitlist::new(waitlist),
            inactivity_notices: InactivityNotices::new(inactivity_notices, inactivity_graces),
            motd: Motd::new(motd_schedule),
            limit_uses: LimitUses::new(limit_uses),
            permissions: Permissions::new(role_permissions),
            rank_waits: RankWaits::default(),
            join_dates: JoinDates::new(join_dates),
            departures: Departures::new(departures),
            notifications: GuildNotifications::default(),
            moderation: Moderation::new(pending_approvals),
            version_notice: VersionNotice::new(announced_version.as_deref(), settings.version()),
            settings,
            connections: Connections::default(),
            bridge_account: BridgeAccount::new(been_in_guild),
            send_queue: SendQueue::default(),
            chat_posts: ChatPosts::default(),
            chat_authors: ChatAuthors::default(),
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
            lookup_commands: LookupCommands::default(),
            next_ranks: NextRanks::default(),
            mayors: Mayors::default(),
            soopy: Soopy::default(),
            market_prices: MarketPrices::default(),
            coleweight: ColeweightReads::default(),
            coleweight_commands: ColeweightCommands::default(),
            global_places: GlobalPlaces::new(&coleweight.places),
            coleweight_rounds: ColeweightRounds::new(coleweight.last_round),
            guild_data: GuildData::new(last_guild_data_read),
            purge: purge::Purge::default(),
            auto_ranks: AutoRanks::new(rank_rules, last_rank_run, skyblock_levels),
            rank_records: RankRecords::new(
                rank_holds,
                ranks_adopted,
                given_ranks,
                grace_periods,
                pending_demotions,
            ),
            coleweight_gains: ColeweightGains::new(coleweight),
            competitions: Competitions::new(competitions),
            full_standings: FullStandings::default(),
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

    #[cfg(test)]
    pub fn handle(&mut self, event: Event, now: Instant) -> Vec<Action> {
        self.handle_traced(event, now).0
    }

    // The actions, and beside them the trace facts of the event, which change nothing that
    // members see.
    pub fn handle_traced(&mut self, event: Event, now: Instant) -> (Vec<Action>, TraceNote) {
        let stopping = matches!(event, Event::ShuttingDown(_));
        let pressed = routes::pressed(&event);
        let first = self.started.is_none();
        self.send_queue.event(now);
        if first {
            self.start_mutes(now);
            self.start_invites(now);
        }
        self.started.get_or_insert(now);
        // Old answers of the player directory go before the event can read them.
        self.directory_tick(now);
        let mut actions = Vec::new();
        if first {
            actions.extend(self.forget_unused_names());
            actions.extend(self.start_downtime(now));
        }
        actions.extend(self.fetch_tick(now));
        // A refusal from a day ago goes before the event, such as a panel, can show it.
        actions.extend(self.game_refusals_tick(now));
        actions.extend(self.apply(event, now));
        actions.extend(self.place_commands());
        if first {
            actions.extend(self.start_waitlist(now));
            actions.extend(self.end_kept_approvals());
        }
        actions.extend(self.connection_tick(now));
        actions.extend(self.in_flight_expired(now));
        actions.extend(self.raw_lines_tick(now));
        actions.extend(self.soopy_tick(now));
        actions.extend(self.expired_confirmations(now));
        actions.extend(self.expired_approvals(now));
        actions.extend(self.expire_bans(now));
        if !stopping {
            actions.extend(self.ban_cards_tick());
        }
        actions.extend(self.expire_inactivity_notices(now));
        actions.extend(self.join_checks_tick(now));
        actions.extend(self.expire_join_requests(now));
        actions.extend(self.expire_notice_replies(now));
        actions.extend(self.motd_schedule_tick(now));
        actions.extend(self.anniversaries_tick(now));
        if !stopping {
            actions.extend(self.competitions_tick(now));
        }
        actions.extend(self.coleweight_round_tick(now));
        actions.extend(self.auto_ranks_tick(now));
        actions.extend(self.guild_data_tick(now));
        actions.extend(self.news_tick(now));
        actions.extend(self.unhandled.due(now));

        actions.extend(self.waitlist_tick(now));
        if !stopping {
            actions.extend(self.alive_tick(now));
            actions.extend(self.backup_tick(now));
        }
        actions.extend(self.close_idle_panels(now));
        self.member_list_tick(now);
        self.speak_check_tick(now);
        actions.extend(self.send_next(now));
        actions.extend(self.redraw_changed_panels(now));
        // The names that the event looks up in the background wait until now, so they go out
        // together.
        actions.extend(self.fetch_tick(now));
        let actions = self.finish_actions(actions, pressed, stopping, now);
        (actions, std::mem::take(&mut self.trace))
    }
}

#[cfg(test)]
pub(crate) mod tests;
