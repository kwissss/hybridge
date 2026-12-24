mod account_joins;
mod account_leaves;
mod account_standing;
mod accounts;
mod action_filters;
mod anniversaries;
mod answer_waits;
mod any_game_line;
mod approvals;
mod auto_accept;
mod auto_link_notices;
mod auto_link_refusals;
mod auto_links;
mod auto_rank_ladders;
mod auto_rank_previews;
mod auto_rank_retries;
mod auto_rank_runs;
mod auto_ranks;
mod backups;
mod banned_joins;
mod banned_messages;
mod bans;
mod blank_marks;
mod boop;
mod bot_reach;
mod chat_authors;
mod chat_look_replies;
mod chat_looks;
mod commands;
mod commands_in_flight;
mod config_changes;
mod connection;
mod connection_alerts;
mod daily_limits;
mod delivery;
mod disabled_features;
mod discord_deletes;
mod discord_inputs;
mod discord_servers;
mod docs;
mod durations;
mod escaped_link_names;
mod escaped_names;
mod escaped_officer_names;
mod escaped_outside_text;
mod expected_cards;
mod feature_permissions;
mod finding_members;
mod full_syncs;
mod fun;
mod fun_text;
mod game_commands;
mod grouped_notices;
mod guild_data;
mod guild_experience;
mod guild_info;
mod guild_notifications;
mod guild_settings;
mod head_emojis;
mod help;
mod hypixel_filters;
mod hypixel_key_checks;
mod hypixel_news;
mod hypixel_profile_links;
mod inactivity;
mod interaction_answers;
mod invitation_names;
mod invitations;
mod invite_rank_limits;
mod invite_ranks;
mod invites;
mod join_requests;
mod join_roles;
mod joining_page;
mod kept_out_slash_commands;
mod kick_and_ban_approvals;
mod kicks;
mod last_seen;
mod late_answers;
mod late_lines;
mod leaving_join_roles;
mod leaving_roles;
mod left_server;
mod line_kinds;
mod link_members;
mod link_members_without_intent;
mod link_notice_buttons;
mod link_review;
mod links;
mod login_notices;
mod login_replies;
mod logout;
mod lookup_fetches;
mod lookups;
mod lost_messages;
mod mark_art;
mod mark_slots;
mod marks;
mod member_card;
mod member_card_buttons;
mod member_list;
mod members_page;
mod membership;
mod moderation;
mod moderation_replies;
mod motd;
mod motd_permission;
mod motd_saves;
mod motd_schedule;
mod mute_sync;
mod name_changes;
mod new_member_ranks;
mod nickname_previews;
mod nicknames;
mod offer_endings;
mod offers;
mod offers_after_relink;
mod officer_actions;
mod officer_replies;
mod old_server_answers;
mod online;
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
mod player_directory;
mod player_post_webhooks;
mod prefixes;
mod purge;
mod purge_kicks;
mod purge_list;
mod queries;
mod queued_sends;
mod rank_limits;
mod rank_picker;
mod rank_reach;
mod raw_lines;
mod recommended;
mod refused_requests;
mod rejoins;
mod relay_counts;
pub(crate) mod render_samples;
mod repeated_commands;
mod replaced_links;

pub(crate) use guild_experience::{day, saved_days};
mod restarts;
mod returning_players;
mod role_answers;
mod role_checks;
mod role_queue;
mod role_refusals;
mod role_sequences;
mod role_steps;
mod role_world;
mod roles;
mod server_commands;
mod setting_entries;
mod setting_forms;
mod settings;
mod setup;
mod silent_connection;
mod skyblock_events;
mod skyblock_lookups;
mod soopy;
mod soopy_callers;
mod starting_cores;
mod stop_alerts;
mod suggestions;
mod sync_reasons;
mod sync_runs;
mod to_discord;
mod to_game;
mod too_fast;
mod top_week;
mod unhandled_lines;
mod unlinks;
mod version_notice;
mod waitlist;
mod waitlist_guild_info;
mod welcome;
mod writes;

use super::*;
use std::time::SystemTime;

use crate::config::Source;
use action_filters::{
    echoed, echoed_parts, posted, sends, sends_over_time, tag_of, untagged, untagged_post,
    without_alerts, without_last_seen, without_saves, without_sends,
};
use discord_inputs::{
    discord, discord_with_id, interaction, message, slash, slash_in, slash_with_roles, user,
};
use expected_cards::{
    alert, audited, card_text, card_to, entry, entry_at, entry_refusals, facts_of, facts_section,
    login_card, notice, notification, titled,
};
use starting_cores::{
    Start, account_login, bot_has_role_sync_permissions, connected_core, connected_core_with,
    core_from, core_with_bot_access, guild_data_read, guild_info_answered, guild_info_sent,
    knows_steve, ranked_core_with, ranked_kept, read_ranks, ready_core, ready_core_with,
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
        .with_notification_channel(Some(GUILD_CHANNEL))
        .with_log_channel(Some(LOG_CHANNEL))
        .with_officer_roles(vec![NonZeroU64::new(OFFICER_ROLE).unwrap()])
        .with_admin_roles(vec![NonZeroU64::new(ADMIN_ROLE).unwrap()])
        .with_lookups(true)
        .with_auto_link(false)
        .with_hypixel_status(false)
        .with_skyblock_updates(false)
        // Most tests check relayed lines as embeds of the name, which chat_looks.rs varies.
        .with_chat_look(ChatLook::Embed)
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
    })
}

const GRAY: u32 = 0xAAAAAA;

// A relayed line in the embed look of the tests' settings: the name without the rank.
fn embed(name: &str, color: u32, lines: &[&str]) -> ChatEmbed {
    ChatEmbed {
        name: name.into(),
        head: Some(format!("https://nmsr.nickac.dev/face/{name}?width=128")),
        color: Some(color),
        text: lines.join("\n"),
        footer: None,
        time: None,
    }
}

fn embeds_to(channel: NonZeroU64, embeds: Vec<ChatEmbed>) -> Action {
    Action::PostChat(ChatPost {
        channel,
        lines: RelayedLines::Embeds(embeds),
        relayed: Vec::new(),
    })
}

// A post of chat lines from the game, which count for the metric of relayed messages.
fn chat_post(channel: NonZeroU64, embeds: Vec<ChatEmbed>, chat: Chat, messages: u32) -> Action {
    Action::PostChat(ChatPost {
        channel,
        lines: RelayedLines::Embeds(embeds),
        relayed: vec![Relayed { chat, messages }],
    })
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

// The bridge account's own line in guild chat, which shows that it is in a guild.
const ONLINE_LINE_BACK: &str = "Guild > [VIP+] TIDEWATERRRRRRRR [GM]: Bridge is online.";

// Shaped like a join notification captured on 2026-12-19, with the bridge account as the
// player.
const ACCOUNT_JOINED: &str = "[VIP+] TIDEWATERRRRRRRR joined the guild!";

const MC_GREEN: u32 = 0x55FF55;

const MC_GOLD: u32 = 0xFFAA00;

const MC_WHITE: u32 = 0xFFFFFF;

const MC_RED: u32 = 0xFF5555;

const MC_DARK_RED: u32 = 0xAA0000;

// Captured on 2026-12-19, with a made-up guild name: what Hypixel shows the joiner, raw
// `§aYou joined §6MyGuild§a!`.
fn you_joined() -> Event {
    Event::ChatLine(ChatText {
        text: "You joined MyGuild!".into(),
        colors: vec![(0, MC_GREEN), (11, MC_GOLD), (18, MC_GREEN)],
    })
}

// captured 2026-12-19: the bridge account's answer as the Guild Master of the test guild.
const GUILD_MASTER: [&str; 18] = [
    "-----------------------------------------------------",
    "                      Guild Master Rank Permissions",
    " - Audit Log",
    " - Change Guild Discord",
    " - Change ranks",
    " - Guild Finder options",
    " - Guild Party",
    " - Guild Settings",
    " - Invite members",
    " - Kick Members",
    " - Modify Guild MOTD",
    " - Modify Guild Name",
    " - Modify Guild Tag",
    " - Mute Members",
    " - Officer Chat",
    " - View Stats",
    "",
    "-----------------------------------------------------",
];

// Hypixel answers the read of the bridge account's permissions with every permission, as for
// the Guild Master.
fn all_permissions(core: &mut Core, now: Instant) {
    for text in GUILD_MASTER {
        core.handle(line(text), now);
    }
}

// The same answer in one packet, as Hypixel sends a framed answer at times.
fn all_permissions_packet() -> Event {
    line(&GUILD_MASTER.join("\n"))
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

// Captured from the bridge account's /g online in the test guild.
const ONLINE_LIST: [&str; 10] = [
    "-----------------------------------------------------",
    "Guild Name: Quiet Harbor Lanterns",
    "",
    "                             -- Guild Master --",
    "[VIP+] TIDEWATERRRRRRRR ●  ",
    "",
    "Total Members: 1",
    "Online Members: 1",
    "Offline Members: 0",
    "-----------------------------------------------------",
];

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

// The same role sync as a member's sync in a sync run, which Event::MemberSynced answers.
fn in_run(mut action: Action) -> Action {
    if let Action::SyncRoles(MemberSync { in_run, .. }) = &mut action {
        *in_run = true;
    }
    action
}

// Discord's answer to this role sync, with the result of each role.
fn role_answer(job: &Action, result: impl Fn(u64) -> RoleResult) -> Event {
    let Action::SyncRoles(MemberSync {
        server,
        member,
        add,
        remove,
        in_run,
        ..
    }) = job
    else {
        panic!("not a role sync: {job:?}");
    };
    let answers = |roles: &[NonZeroU64]| {
        (roles.iter())
            .map(|&role| (role, result(role.get())))
            .collect()
    };
    Event::MemberSynced {
        server: *server,
        member: *member,
        in_run: *in_run,
        outcome: SyncOutcome::Answered {
            given: answers(add),
            taken: answers(remove),
            nickname: NicknameResult::Done,
        },
    }
}

fn confirmed(job: &Action) -> Event {
    role_answer(job, |_| RoleResult::Done)
}

// Discord's answer to a sync of only the nickname.
fn renamed(member: NonZeroU64, in_run: bool, nickname: NicknameResult) -> Event {
    Event::MemberSynced {
        server: Some(SERVER),
        member,
        in_run,
        outcome: SyncOutcome::Answered {
            given: Vec::new(),
            taken: Vec::new(),
            nickname,
        },
    }
}

// A role sync that leaves before the core knows the bridge's server.
fn without_server(mut action: Action) -> Action {
    if let Action::SyncRoles(MemberSync { server, .. }) = &mut action {
        *server = None;
    }
    action
}

// A role sync whose rename does not go to a member with one of these roles.
fn keeping_name(mut action: Action, roles: &[u64]) -> Action {
    if let Action::SyncRoles(MemberSync {
        roles_keeping_name, ..
    }) = &mut action
    {
        *roles_keeping_name = (roles.iter())
            .map(|&role| NonZeroU64::new(role).unwrap())
            .collect();
    }
    action
}

fn feed_online_list(core: &mut Core, now: Instant) -> Vec<Action> {
    ONLINE_LIST
        .iter()
        .flat_map(|text| core.handle(line(text), now))
        .collect()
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

// Hypixel's refusals of a line, as captured.
const REPEAT: &str = "You cannot say the same message twice!";
const TOO_FAST: &str = "You are sending commands too fast! Please slow down.";
const TOO_MANY: &str = "You are sending too many commands! Please try again in a few seconds.";
const SPAM: &str = "Blocked excessive spam!";

const REJECTIONS: [&str; 7] = [
    REPEAT,
    "Advertising is against the rules. You will receive a punishment on the server if you attempt to advertise.",
    "We blocked your comment \"hi\" because it is not allowed!",
    "You don't have access to the officer chat!",
    "Your mute will expire in 6d 23h 59m",
    "You're currently guild muted for 59m 59s!",
    "You must be in a guild to use this command!",
];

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
