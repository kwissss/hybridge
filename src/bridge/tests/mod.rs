mod account_joins;
mod account_leaves;
mod account_problems;
mod account_standing;
mod accounts;
mod action_filters;
mod admin_users;
mod anniversaries;
mod answer_ages;
mod answer_posts;
mod answer_waits;
mod any_game_line;
mod approvals;
mod auto_accept;
mod auto_accept_waits;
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
mod bestiary_pages;
mod bestiary_requests;
mod bingo;
mod blank_marks;
mod board_lines;
mod bold_answers;
mod bold_lines;
mod boop;
mod boop_refusals;
mod bot_reach;
mod calc;
mod chat_authors;
mod chat_look_replies;
mod chat_looks;
mod chat_only_commands;
mod chat_uuids;
mod coleweight;
mod coleweight_costs;
mod coleweight_gains;
mod coleweight_gaps;
mod coleweight_joins;
mod coleweight_next_ranks;
mod coleweight_previews;
mod coleweight_ranks;
mod coleweight_rounds;
mod coleweight_top;
mod coleweight_waitlist;
mod collection_requests;
mod collections;
mod commands;
mod commands_in_flight;
mod commissions;
mod competition_deadlines;
mod competition_full_standings;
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
mod delivery;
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
mod floors;
mod forge;
mod fossils;
mod full_syncs;
mod fun;
mod fun_text;
mod game_commands;
mod game_lines;
mod garden;
mod global_places;
mod grey_card_buttons;
mod grouped_notices;
mod guild_by_name;
mod guild_data;
mod guild_info;
mod guild_key_refusals;
mod guild_keys;
mod guild_master;
mod guild_minimums;
mod guild_notifications;
mod guild_of;
mod guild_settings;
mod head_emojis;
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
mod line_kinds;
mod link_members;
mod link_members_without_intent;
mod link_message;
mod link_message_edits;
mod link_message_form;
mod link_message_ranks;
mod link_notice_buttons;
mod link_notices;
mod link_profile_reads;
mod link_review;
mod links;
mod listed_requests;
mod live_answers;
mod login_hold;
mod login_notices;
mod login_replies;
mod logout;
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
mod mining;
mod moderation;
mod moderation_replies;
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
mod new_member_ranks;
mod next_mayor;
mod next_mayor_perks;
mod next_rank_old_names;
mod next_rank_promotions;
mod next_rank_runs;
mod next_ranks;
mod nickname_previews;
mod nicknames;
mod nucleus;
mod offer_endings;
mod offers;
mod offers_after_relink;
mod officer_actions;
mod officer_replies;
mod offline_joins;
mod old_answers;
mod old_answers_on_full_lines;
mod old_answers_that_do_not_count;
mod old_listed_names;
mod old_name_bridge;
mod old_name_roles;
mod old_networths;
mod old_server_answers;
mod online;
mod ores;
mod other_guild;
mod other_guild_bans;
mod other_guild_commands;
mod other_guild_features;
mod other_guild_lists;
mod other_guild_logins;
mod outbox;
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
mod pending_approvals;
mod permissions;
mod pet;
mod player_directory;
mod player_links;
mod player_logs;
mod player_post_webhooks;
mod player_stats;
mod posts_without_id;
mod prefixes;
mod privacy_run;
mod profile_facts;
mod profile_finds;
mod profile_lookups;
mod profile_names;
mod profiles;
mod purge;
mod purge_kicks;
mod purge_list;
mod purge_notices;
mod purge_spare;
mod queries;
mod queued_sends;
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
pub(crate) mod render_samples;
mod repeat_endings;
mod repeated_commands;
mod repeated_messages;
mod replaced_links;
mod request_cause_tries;
pub(crate) mod request_causes;

mod restarts;
mod returning_players;
mod role_answers;
mod role_checks;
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
mod short_names;
mod sign_up_posts;
mod silent_connection;
mod skyblock_events;
mod skyblock_lookups;
mod staff_summary;
mod starting_cores;
mod stop_alerts;
mod suggestions;
mod sync_reasons;
mod sync_runs;
mod throttled_reads;
mod to_discord;
mod to_game;
mod too_fast;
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
mod writes;

use super::*;
use std::num::NonZeroU64;
use std::time::{Duration, SystemTime};

use crate::config::Source;
use action_filters::{
    echoed, echoed_parts, posted, sends, sends_over_time, shown_back, shown_over_time, tag_of,
    untagged, untagged_post, without_alerts, without_last_seen, without_saves, without_sends,
};
use discord_inputs::{
    control_press, discord, discord_with_id, interaction, message, slash, slash_in,
    slash_with_roles, user,
};
use expected_cards::{
    alert, audited, card_text, card_to, entry, entry_at, entry_refusals, facts_of, facts_section,
    login_card, notice, notification, titled,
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

// A relayed line in the look of the tests' settings: the name without the rank or the head.
fn said_card(name: &str, color: u32, lines: &[&str]) -> Card {
    Card {
        color: Some(color),
        head: None,
        waits: None,
        sections: vec![
            format!("**{}**", name.replace('_', "\\_")),
            lines.join("\n"),
        ],
        buttons: Vec::new(),
        footnote: None,
        spaced: true,
    }
}

fn line_card_to(channel: NonZeroU64, card: Card) -> Action {
    Action::PostChat(ChatPost {
        channel,
        lines: RelayedLines::Card(card),
        pings: Vec::new(),
        relayed: Vec::new(),
    })
}

// A post of chat lines from the game, which count for the metric of relayed messages.
fn chat_post(channel: NonZeroU64, card: Card, chat: Chat, messages: u32) -> Action {
    untagged_post(Post::Chat(ChatPost {
        channel,
        lines: RelayedLines::Card(card),
        pings: Vec::new(),
        relayed: vec![Relayed { chat, messages }],
    }))
}

fn relay(core: &mut Core, event: Event) -> Vec<Action> {
    without_last_seen(core.handle(event, Instant::now()))
}

fn join_card(section: &str) -> Action {
    Action::PostCard {
        channel: GUILD_CHANNEL,
        card: Card {
            footnote: None,
            spaced: false,
            color: Some(GREEN),
            head: None,
            waits: None,
            sections: vec![section.into()],
            buttons: Vec::new(),
        },
    }
}

// A card whose player the player directory knows, so it shows the player's head large.
fn known(mut action: Action, uuid: PlayerUuid) -> Action {
    match &mut action {
        Action::PostCard { card, .. }
        | Action::Post {
            post: Post::Card { card, .. },
            ..
        }
        | Action::EditMessage { card, .. }
        | Action::DirectMessage { card, .. }
        | Action::Respond {
            response: Response::UpdateCard(card) | Response::PrivateCard(card),
            ..
        } => card.head = Some(CardHead::Thumbnail(uuid)),
        _ => panic!("{action:?} has no card"),
    }
    action
}

// Hypixel's answer to the read of the guild info after a login, in one packet.
fn guild_info_packet() -> Event {
    line(&queries::INFO.join("\n"))
}

fn guild_info_read() -> Action {
    Action::SendInGame("g info".into())
}

// The card for the line "[VIP] Steve joined the guild!".
fn steve_joined() -> Action {
    join_card("### 👋 [VIP] Steve joined the guild!")
}

const ONLINE_QUERY: &str = "g online";

fn reply(token: &str, card: Card, ephemeral: bool) -> Action {
    Action::Respond {
        interaction: interaction(token),
        response: if ephemeral {
            Response::PrivateCard(card)
        } else {
            Response::Card(card)
        },
    }
}

fn answer(title: &str, text: &str, color: u32) -> Card {
    titled(title, text, color, &[])
}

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

// Made with a Java port of UrlFormatter.kt from shrimple-guild/pridge at 480d447.
const PRIDGE_VECTORS: [(&str, &str); 5] = [
    ("https://example.com", "bõъфs#юÌãá5GćáU]Aяжzs&CJQ[+9vщἱ"),
    (
        "https://tenor.com/view/cat-dance-gif-12345",
        "xцъMἶч2зchŸÎÙćqHêVCÍьÛyĉ#тòçй#Üòa#7tÕljbxÌ0ÕFTPёqэvyἶz9]",
    ),
    (
        "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
        "QÙô1ÜâWÍñŒF?чiõLйÑÜéщἳk+qяôxAHquюèóp{XT]нèйùoфDYúмтÙÌõZ42",
    ),
    (
        "https://cdn.discordapp.com/attachments/1555310394518540460/1444000000000000000/image.png?ex=692b1c3e&is=6929cabe&hm=0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef&",
        "щ|8улœrëçяgÎыW+0fἶwцÍёeщqëh]ùыиюHnŒ|zoN-ÎἶйôòжaSюvL9{üãзἲйôÌἰ-ъXJĉнÏQ&ç]RrC25ù=ëзZyv{ÚdTкzäJvûGшõÜ-WLYἴOÌn[v7ÚDéÚK0éÏ=&ZÖ3ушÍдἷуÖ",
    ),
    (
        "https://de.wikipedia.org/wiki/Größe",
        "ÕyÚSNhJAiF1êe4+ûf025u2шÛZhŸἷòDἴ4ἰэ+ÑñqἵDŸ&ÑцLu1ĉ",
    ),
];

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
