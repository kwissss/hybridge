mod account_joins;
mod account_leaves;
mod account_problems;
mod account_standing;
mod accounts;
mod action_filters;
mod admin_users;
mod alert_role;
mod anniversaries;
mod answer_ages;
mod answer_posts;
mod answer_waits;
mod any_game_line;
mod approvals;
mod auto_accept;
mod auto_accept_waits;
mod auto_link_on_join;
mod auto_link_undo;
mod auto_rank_ladders;
mod auto_rank_old_names;
mod auto_rank_previews;
mod auto_rank_runs;
mod auto_ranks;
mod auto_ranks_without_key;
mod background_reads;
mod backups;
mod ban_cards;
mod banned_joins;
mod banned_messages;
mod banned_request_cards;
mod bans;
mod best_levels;
mod bestiary;
mod bestiary_areas;
mod bestiary_milestones;
mod bestiary_pages;
mod bestiary_requests;
mod bingo;
mod blank_marks;
mod board_heads;
mod board_lines;
mod bold_answers;
mod bold_lines;
mod boo;
mod boop;
mod boop_refusals;
mod bot_reach;
mod calc;
mod chat_authors;
mod chat_look_replies;
mod chat_looks;
mod chat_only_commands;
mod chat_uuids;
mod chip_hours;
mod chip_payments;
mod chips;
mod coin_changes;
mod coleweight;
mod coleweight_costs;
mod coleweight_ended_requests;
mod coleweight_gains;
mod coleweight_gaps;
mod coleweight_joins;
mod coleweight_next_rank_lines;
mod coleweight_next_ranks;
mod coleweight_previews;
mod coleweight_ranks;
mod coleweight_refusals;
mod coleweight_rounds;
mod coleweight_run_throttles;
mod coleweight_top;
mod coleweight_waitlist;
mod collection_requests;
mod collections;
mod command_gains;
mod command_names;
mod commands;
mod commands_in_flight;
mod commissions;
mod competition_cards;
mod competition_deadlines;
mod competition_full_standings;
mod competition_heads;
mod competition_lines;
mod competition_page;
mod competition_reads;
mod competition_removals;
mod competition_sign_ups;
mod competition_standings;
mod competition_starts;
mod competition_upkeep;
mod competition_world;
mod config_changes;
mod connection;
mod connection_alerts;
mod daily_limits;
mod daily_run_requests;
mod deleted_lines;
mod delivery;
mod denied_request_answers;
mod denied_requests;
mod dice_board;
mod dice_rolls;
mod dice_stats;
mod dice_text;
mod dice_wins;
mod disabled_features;
mod discord_deletes;
mod discord_inputs;
mod discord_servers;
mod docs;
mod dojo;
mod dropped_join_roles;
mod durations;
mod eight_ball_answers;
mod escaped_link_names;
mod escaped_names;
mod escaped_officer_names;
mod escaped_outside_text;
mod events;
mod every_line_kind;
mod expected_cards;
mod expired_requests;
mod faction;
mod failed_reads;
mod feature_permissions;
mod fetchur;
mod finding_members;
mod fire_sale;
mod first_listed;
mod floors;
mod forge;
mod fossils;
mod full_syncs;
mod fun;
mod fun_text;
mod gain_lines;
pub mod gains;
mod game_commands;
mod game_lines;
mod game_looks;
mod garden;
mod global_places;
mod grey_card_buttons;
mod grouped_notices;
mod guild_by_name;
mod guild_data;
mod guild_experience;
mod guild_info;
mod guild_key_refusals;
mod guild_keys;
mod guild_master;
mod guild_minimums;
mod guild_notifications;
mod guild_of;
mod guild_settings;
mod head_emojis;
mod head_places;
mod held_demotions;
mod help;
mod help_cards;
mod help_pages;
mod help_words;
mod hotf;
mod hypixel_filters;
mod hypixel_key_checks;
mod hypixel_maintenance;
mod hypixel_news;
mod hypixel_profile_links;
mod inactivity;
mod interaction_answers;
mod invitation_cards;
mod invitation_names;
mod invitations;
mod invite_rank_limits;
mod invite_ranks;
mod invites;
mod item_search;
mod jacob;
mod join_dates;
mod join_link_endings;
mod join_link_reconnects;
mod join_links;
mod join_links_outside_guild;
mod join_reads;
mod join_request_stats;
mod join_requests;
mod join_roles;
mod joining_page;
mod kept_ban_cards;
mod kept_guild_ranks;
mod kept_out_after_unlink;
mod kept_out_slash_commands;
mod kick_and_ban_approvals;
mod kicks;
mod last_run;
mod last_seen;
mod late_answers;
mod late_lines;
mod late_names;
mod leaving_join_roles;
mod leaving_roles;
mod left_server;
mod level_with_overflow;
mod limbo;
mod limited_commands;
mod line_kinds;
mod link_and_sign_up;
mod link_answers;
mod link_members;
mod link_members_large_server;
mod link_members_without_intent;
mod link_message;
mod link_message_edits;
mod link_message_form;
mod link_message_progress;
mod link_message_ranks;
mod link_notice_buttons;
mod link_notices;
mod link_profile_reads;
mod link_review;
mod links;
mod listed_requests;
mod live_answers;
mod log_entries;
mod login_hold;
mod login_language;
mod login_notices;
mod login_replies;
mod logout;
mod logout_saved_login;
mod lookup_fetches;
mod lookup_overviews;
mod lookups;
mod lost_messages;
mod lost_replies;
mod mark_art;
mod mark_slots;
mod market_prices;
mod marks;
mod mayor;
mod mayor_heads;
mod me_in_commands;
mod member_card;
mod member_card_buttons;
mod member_list;
mod member_list_order;
mod member_list_reads;
mod members_page;
mod membership;
mod mentioned_names;
mod mentions;
mod message_privacy;
mod message_privacy_lines;
mod message_privacy_stops;
mod minecraft_names;
mod mining;
mod missed_logins;
mod moderation;
mod moderation_replies;
mod mojang_limits;
mod motd;
mod motd_permission;
mod motd_saves;
mod motd_schedule;
mod museums;
pub(crate) mod mute_sync;
mod name_changes;
mod name_pings;
pub(crate) mod named_players;
mod networth;
mod networth_profiles;
mod networth_reads;
mod new_member_ranks;
mod next_mayor;
mod next_mayor_perks;
mod next_rank_cards;
mod next_rank_line_ends;
mod next_rank_old_names;
mod next_rank_promotions;
mod next_rank_runs;
mod next_ranks;
mod nickname_previews;
mod nicknames;
mod notice_dms;
mod notification_looks;
mod notifications_switch;
mod nucleus;
mod offer_endings;
mod offers;
mod offers_after_relink;
mod officer_actions;
mod officer_answers;
mod officer_inactivity;
mod officer_lines;
mod officer_replies;
mod offline_joins;
mod offline_times;
mod old_answers;
mod old_answers_from_two_reads;
mod old_answers_on_full_lines;
mod old_answers_that_do_not_count;
mod old_listed_names;
mod old_name_bridge;
mod old_name_roles;
mod old_networths;
mod old_server_answers;
mod online;
mod only_linked;
mod ores;
mod other_guild;
mod other_guild_bans;
mod other_guild_commands;
mod other_guild_features;
mod other_guild_lists;
mod other_guild_logins;
mod outages;
mod outbox;
mod outside_alerts;
mod outside_refusals;
mod own_permissions;
mod page_marks;
mod pages_without_guild;
mod panel;
mod panel_access;
mod panel_components;
mod panel_lists;
mod panel_overview;
mod panel_redraws;
mod panel_topics;
mod patch_notes;
mod pending_approvals;
mod permissions;
mod personal_bests;
mod pet;
mod player_directory;
mod player_history;
mod player_links;
mod player_logs;
mod player_post_webhooks;
mod player_records;
mod player_stats;
mod polls;
mod posts_without_id;
mod prefixes;
mod pridge_gain_lines;
mod privacy_run;
mod profile_facts;
mod profile_finds;
mod profile_line;
mod profile_lookups;
mod profile_names;
mod profiles;
mod purge;
mod purge_gaps;
mod purge_kicks;
mod purge_list;
mod purge_never_seen;
mod purge_notices;
mod purge_rechecks;
mod purge_spare;
mod purge_waiting_kicks;
mod queries;
mod query_facts;
mod queued_sends;
mod rank_check_looks;
mod rank_demotion_previews;
mod rank_demotion_reads;
mod rank_demotions;
mod rank_grace_next_ranks;
mod rank_grace_notices;
mod rank_grace_rules;
mod rank_graces;
mod rank_holds;
mod rank_limits;
mod rank_picker;
mod rank_reach;
mod rank_run_ends;
mod rank_run_starts;
mod ranks_without_members;
mod raw_lines;
mod reaction_bridge;
mod reaction_lines;
mod reactions;
mod recommended;
mod refused_requests;
mod rejected_keys;
mod rejoins;
mod relay_counts;
mod releases;
pub(crate) mod render_samples;
mod repeat_endings;
mod repeated_commands;
mod repeated_messages;
mod replaced_links;
mod request_card_facts;
mod request_cause_tries;
pub(crate) mod request_causes;
mod request_limits;
mod requirements;

mod resent_messages;
mod restarts;
mod returning_players;
mod role_answers;
mod role_checks;
mod role_member_lists;
mod role_queue;
mod role_refusals;
mod role_sequences;
mod role_steps;
mod role_sync_jobs;
mod role_world;
mod roles;
mod sacks;
mod seen;
mod seen_kept_answers;
mod server_commands;
mod setting_entries;
mod setting_forms;
mod settings;
mod setup;
mod shared_refusals;
mod short_names;
mod sign_up_posts;
mod silent_connection;
mod skyblock_events;
mod skyblock_lookups;
mod staff_summary;
mod starting_cores;
mod still_away;
mod stop_alerts;
mod suggestions;
mod sync_reasons;
mod sync_run_entries;
mod sync_runs;
mod taken_links;
mod throttled_reads;
mod to_discord;
mod to_game;
mod too_fast;
mod top_today;
mod top_week;
mod traps;
mod typed_uuids;
mod unanswered_old_names;
mod unhandled_lines;
mod unlinks;
mod unnamed_request_cards;
mod uuid_lines;
mod version_notice;
mod waitlist;
mod waitlist_guild_info;
mod waitlist_level;
mod weather;
mod welcome;
mod worst_name_profiles;
mod worst_name_rows;
mod worst_names;
mod worst_profile;
mod writes;

use super::*;
use std::num::NonZeroU64;
use std::time::{Duration, SystemTime};

use crate::config::Source;
use action_filters::{
    echoed, echoed_parts, posted, sends, sends_over_time, shown_back, shown_over_time, tag_of,
    untagged, untagged_post, without_alerts, without_last_seen, without_player_history,
    without_saves, without_sends,
};
use discord_inputs::{
    control_press, discord, discord_with_id, interaction, message, slash, slash_in,
    slash_with_roles, user,
};
use expected_cards::{
    GAP, answer, banned_alert, bridge_alert, card_text, card_to, chat_post, disconnected_alert,
    entry_refusals, entry_texts, facts_of, facts_section, host_stop_alert, join_card, key_alert,
    known, limit_alert, line_card_to, log_alert, log_card, log_entry, login_card, muted_alert,
    not_connected, not_posted, not_updatable, notice, notification, problem_alert, refusal_at,
    refused_card, reply, said_card, sectioned, shown_text, status_card, steve_joined, titled,
    too_soon, unchecked_alert, unmuted_alert, untitled, whole_text, without_tries,
};
use game_lines::{
    ACCOUNT_JOINED, GUILD_MASTER, MC_DARK_RED, MC_GOLD, MC_GREEN, MC_RED, MC_WHITE,
    ONLINE_LINE_BACK, ONLINE_LIST, REJECTIONS, REPEAT, SPAM, TOO_FAST, TOO_MANY, all_permissions,
    all_permissions_packet, feed_online_list, you_joined,
};
use role_sync_jobs::{confirmed, in_run, keeping_name, renamed, role_answer, without_server};
use starting_cores::{
    Start, account_login, bot_has_role_sync_permissions, connected_core, connected_core_with,
    core_from, core_with_bot_access, guild_info_answered, guild_info_sent, knows_steve,
    member_list_came, ranked_core_with, ranked_kept, read_ranks, ready_core, ready_core_with,
    settled_core, settled_core_with,
};

const VERSION: &str = env!("CARGO_PKG_VERSION");

const GUILD_CHANNEL: NonZeroU64 = NonZeroU64::new(42).unwrap();

const OFFICER_CHANNEL: NonZeroU64 = NonZeroU64::new(43).unwrap();

// A channel that is no bridge channel, such as the log channel.
const OTHER_CHANNEL: NonZeroU64 = NonZeroU64::new(44).unwrap();

const LOG_CHANNEL: NonZeroU64 = NonZeroU64::new(45).unwrap();

const MESSAGE_ID: NonZeroU64 = NonZeroU64::new(1000).unwrap();

// The bridge's Discord server, where the slash commands and presses come from.
const SERVER: NonZeroU64 = NonZeroU64::new(800).unwrap();

const OTHER_SERVER: NonZeroU64 = NonZeroU64::new(801).unwrap();

fn access_on(server: NonZeroU64, access: BotAccess) -> Event {
    Event::BotAccess { server, access }
}

// The bot's access on the bridge's server, which lists the bridge channels of settings() as the
// adapter lists every channel of the server.
fn bot_access(mut access: BotAccess) -> Event {
    for channel in [GUILD_CHANNEL, OFFICER_CHANNEL, LOG_CHANNEL] {
        access.channels.entry(channel).or_insert(true);
    }
    access_on(SERVER, access)
}

// The bot's access with these permissions in the guild channel.
fn in_guild_channel(permissions: &[(ChannelPermission, bool)]) -> Event {
    bot_access(BotAccess {
        channel_permissions: (permissions.iter())
            .map(|&(permission, granted)| ((GUILD_CHANNEL, permission), granted))
            .collect(),
        ..BotAccess::default()
    })
}

fn unix_time(seconds: u64) -> SystemTime {
    std::time::UNIX_EPOCH + Duration::from_secs(seconds)
}

// Seconds after the wall clock of settings(). ready_core starts 2 seconds after it.
fn wall(seconds: u64) -> SystemTime {
    unix_time(1_700_000_000 + seconds)
}

// The store tests build their UUIDs and name their players with these too.
pub(crate) const fn player_uuid(text: &str) -> PlayerUuid {
    PlayerUuid::parse(text).unwrap()
}

// The test players, one UUID for each name. PolarBlunk's and Steve's are Mojang's.
pub(crate) const POLARBLUNK: PlayerUuid = player_uuid("02dc5178f7ec425484011a57a7442a2f");
pub(crate) const STEVE: PlayerUuid = player_uuid("8667ba71b85a4004af54457a9734eed7");
pub(crate) const ALEX: PlayerUuid = player_uuid("a1e0a1e0a1e0a1e0a1e0a1e0a1e0a1e0");
const BOB: PlayerUuid = player_uuid("b0bb0bb0bb0bb0bb0bb0bb0bb0bb0bb0");
const CARL: PlayerUuid = player_uuid("ca410000ca410000ca410000ca410000");
const DAVE: PlayerUuid = player_uuid("da7eda7eda7eda7eda7eda7eda7eda7e");

// Guild members as (UUID, name, Unix time when the bridge last saw them). The player directory
// knows each name since that time.
fn seen_members(rows: &[(PlayerUuid, &str, u64)]) -> Kept {
    Kept {
        last_seen: rows
            .iter()
            .map(|(uuid, _, at)| Seen {
                uuid: *uuid,
                at: unix_time(*at),
            })
            .collect(),
        player_names: rows
            .iter()
            .map(|(uuid, name, at)| PlayerName {
                uuid: *uuid,
                name: (*name).into(),
                at: unix_time(*at),
            })
            .collect(),
        ..Kept::default()
    }
}

fn settings() -> Settings {
    Settings::default()
        .with_guild_channel(Some(GUILD_CHANNEL))
        .with_officer_channel(Some(OFFICER_CHANNEL))
        .with_log_channel(Some(LOG_CHANNEL))
        .with_officer_roles(vec![NonZeroU64::new(OFFICER_ROLE).unwrap()])
        .with_admin_roles(vec![NonZeroU64::new(ADMIN_ROLE).unwrap()])
        .with_lookups(true)
        // coleweight.rs and the files beside it turn it on.
        .with_coleweight(false)
        .with_hypixel_status(false)
        .with_skyblock_updates(false)
        .with_patch_notes(false)
        // A relayed line then waits for no head, and chat_looks.rs varies the look.
        .with_card_head(HeadSize::Off)
        .with_chat_guild_rank(false)
        .with_wall_start(std::time::UNIX_EPOCH + Duration::from_secs(1_700_000_000))
}

const OFFICER_ROLE: u64 = 21;

const ADMIN_ROLE: u64 = 22;

const GREEN: u32 = 0x57F287;

const RED: u32 = 0xED4245;

const YELLOW: u32 = 0xFEE75C;

const BLURPLE: u32 = 0x5865F2;

fn line(text: &str) -> Event {
    Event::ChatLine(ChatText {
        text: text.into(),
        colors: Vec::new(),
        sender: None,
    })
}

const GRAY: u32 = 0xAAAAAA;

fn relay(core: &mut Core, event: Event) -> Vec<Action> {
    without_last_seen(core.handle(event, Instant::now()))
}

// Hypixel's answer to the read of the guild info after a login, in one packet.
fn guild_info_packet() -> Event {
    line(&queries::INFO.join("\n"))
}

fn guild_info_read() -> Action {
    Action::SendInGame("g info".into())
}

// captured 2027-01-01: the header of the tab list after a login in English.
const ENGLISH_HEADER: &str = "You are playing on MC.HYPIXEL.NET";

fn english_header() -> Event {
    Event::TabHeader(ENGLISH_HEADER.into())
}

// Hypixel shows right after a login that the language of the bridge account is English.
fn with_header(event: Event) -> Vec<Event> {
    let login = event == Event::Connected(Side::Minecraft);
    let header = login.then(english_header);
    [event].into_iter().chain(header).collect()
}

fn logs_in(core: &mut Core, now: Instant) -> Vec<Action> {
    with_header(Event::Connected(Side::Minecraft))
        .into_iter()
        .flat_map(|event| core.handle(event, now))
        .collect()
}

const ONLINE_QUERY: &str = "g online";

fn gc(text: &str) -> Action {
    Action::SendInGame(format!("gc {text}"))
}

// The game shows each line of the bridge account in guild chat, which tells that the line went
// out and lets the next line go.
fn echo(text: &str) -> Event {
    line(&format!("Guild > [VIP+] TIDEWATERRRRRRRR [GM]: {text}"))
}

fn limbo() -> Action {
    Action::SendInGame("limbo".into())
}

fn rejected(id: NonZeroU64) -> Action {
    Action::AddReaction {
        channel: GUILD_CHANNEL,
        message: id,
        emoji: ReactionEmoji::Unicode("❌"),
    }
}

fn lost(id: NonZeroU64, reason: LostReason) -> Action {
    Action::MessageLost(LostMessage {
        message: MessageRef {
            channel: GUILD_CHANNEL,
            message: id,
        },
        chat: Chat::Guild,
        reason,
    })
}

fn censored(id: u64, emoji: &'static str) -> Action {
    Action::AddReaction {
        channel: GUILD_CHANNEL,
        message: NonZeroU64::new(id).unwrap(),
        emoji: ReactionEmoji::Unicode(emoji),
    }
}

fn online_line() -> Action {
    gc("Bridge is online.")
}

// A guild notification card waits up to 5 seconds for the lookup of its player.
fn after_the_wait(core: &mut Core, event: Event, now: Instant) -> Vec<Action> {
    let mut actions = core.handle(event, now);
    actions.extend(core.handle(Event::Tick, now + Duration::from_secs(5)));
    actions
}

// A Mojang or Hypixel answer that the API gave with status 200.
fn fetched(fetch: Fetch, body: &str) -> Event {
    fetched_with_limit(fetch, 200, body, None)
}

// Mojang's answer that no player has the name, which is in lowercase.
fn no_player(name: &str) -> Event {
    fetched_with_limit(Fetch::UuidOfName(name.into()), 404, "", None)
}

fn fetched_with_limit(
    fetch: Fetch,
    status: u16,
    body: &str,
    rate_limit: Option<RateLimit>,
) -> Event {
    Event::Fetched(Fetched {
        fetch,
        result: Ok(ApiResponse {
            status,
            body: body.into(),
            rate_limit,
            retry_after: None,
        }),
    })
}
