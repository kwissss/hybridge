mod accounts;
mod anniversaries;
mod approvals;
mod auto_accept;
mod auto_link_notices;
mod auto_link_refusals;
mod auto_links;
mod auto_rank_runs;
mod auto_ranks;
mod banned_joins;
mod bans;
mod boop;
mod chat_authors;
mod chat_styles;
mod commands;
mod commands_in_flight;
mod config_changes;
mod connection;
mod daily_limits;
mod delivery;
mod disabled_features;
mod discord_servers;
mod durations;
mod expected_cards;
mod feature_permissions;
mod game_commands;
mod guild_notifications;
mod guild_settings;
mod head_emojis;
mod help;
mod hypixel_filters;
mod hypixel_news;
mod inactivity;
mod invite_rank_limits;
mod invite_ranks;
mod invites;
mod join_requests;
mod joining_page;
mod kicks;
mod last_seen;
mod links;
mod login_notices;
mod lookups;
mod member_card;
mod member_list;
mod members_page;
mod membership;
mod moderation;
mod moderation_replies;
mod motd;
mod motd_saves;
mod motd_schedule;
mod mute_sync;
mod name_changes;
mod nicknames;
mod offers;
mod officer_actions;
mod online;
mod panel;
mod panel_access;
mod panel_components;
mod panel_lists;
mod panel_redraws;
mod panel_topics;
mod pending_approvals;
mod permissions;
mod player_directory;
mod purge;
mod purge_kicks;
mod queries;
mod rank_limits;
mod rank_picker;
mod rank_reach;
mod relay_counts;
mod restarts;
mod returning_players;
mod roles;
mod setting_entries;
mod setting_forms;
mod settings;
mod setup;
mod skyblock_lookups;
mod suggestions;
mod to_discord;
mod to_game;
mod unhandled_lines;
mod waitlist;
mod welcome;
mod writes;

use super::*;
use std::time::SystemTime;

use crate::config::Source;
use expected_cards::{
    alert, audited, card_text, card_to, entry, entry_at, entry_refusals, facts_of, facts_section,
    notice, notification, titled,
};

const GUILD_CHANNEL: NonZeroU64 = NonZeroU64::new(42).unwrap();

const OFFICER_CHANNEL: NonZeroU64 = NonZeroU64::new(43).unwrap();

// A channel that is no bridge channel, such as the log channel.
const OTHER_CHANNEL: NonZeroU64 = NonZeroU64::new(44).unwrap();

const LOG_CHANNEL: NonZeroU64 = NonZeroU64::new(45).unwrap();

const MESSAGE_ID: NonZeroU64 = NonZeroU64::new(1000).unwrap();

// The bridge's Discord server, where the panel inputs come from.
const SERVER: NonZeroU64 = NonZeroU64::new(800).unwrap();

const OTHER_SERVER: NonZeroU64 = NonZeroU64::new(801).unwrap();

fn access_on(server: NonZeroU64, access: BotAccess) -> Event {
    Event::BotAccess { server, access }
}

// The bot's access on the bridge's server, which lists the guild channel as the adapter lists
// every channel of the server.
fn bot_access(mut access: BotAccess) -> Event {
    access.channels.entry(GUILD_CHANNEL).or_insert(true);
    access_on(SERVER, access)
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

// A relayed line in the default chat style: the name without the rank.
fn embed(name: &str, color: u32, lines: &[&str]) -> ChatEmbed {
    ChatEmbed {
        name: name.into(),
        head: format!("https://mc-heads.net/avatar/{name}"),
        color,
        text: lines.join("\n"),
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

// Lines wait up to a second for more lines, so the post comes with a tick.
fn relay(core: &mut Core, event: Event) -> Vec<Action> {
    let now = Instant::now();
    let mut actions = core.handle(event, now);
    actions.extend(core.handle(Event::Tick, now + Duration::from_secs(1)));
    without_last_seen(actions)
}

// Each member in chat or in a guild notification gets a last seen time through Mojang.
fn without_last_seen(actions: Vec<Action>) -> Vec<Action> {
    without_saves(actions)
        .into_iter()
        .filter(|action| !matches!(action, Action::Fetch(Fetch::UuidOfName(_))))
        .collect()
}

// The kept state changes with most events, and a test of what members see does not look at it.
fn without_saves(actions: Vec<Action>) -> Vec<Action> {
    actions
        .into_iter()
        .filter(|action| !matches!(action, Action::Save(_)))
        .collect()
}

fn join_card(section: &str) -> Action {
    Action::PostCard {
        channel: GUILD_CHANNEL,
        card: Card {
            color: GREEN,
            head: None,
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

// The tag of the one post among the actions whose message ID the core waits for.
fn tag_of(actions: &[Action]) -> PostTag {
    let mut tags = actions.iter().filter_map(|action| match action {
        Action::Post { tag, .. } => Some(*tag),
        _ => None,
    });
    let tag = tags.next().expect("a post");
    assert_eq!(tags.next(), None, "one post");
    tag
}

// The core makes the tag of each post, so a test of what it posts leaves the tag out.
fn untagged(mut actions: Vec<Action>) -> Vec<Action> {
    for action in &mut actions {
        if let Action::Post { tag, .. } = action {
            *tag = PostTag::default();
        }
    }
    actions
}

fn untagged_post(post: Post) -> Action {
    Action::Post {
        tag: PostTag::default(),
        post,
    }
}

// Discord's answer to the one post among the actions.
fn posted(actions: &[Action], message: Option<MessageRef>) -> Event {
    Event::Posted {
        tag: tag_of(actions),
        message,
    }
}

// The card for the line "[VIP] Steve joined the guild!".
fn steve_joined() -> Action {
    join_card("### 👋 [VIP] Steve joined the guild!")
}

// Captured from the bridge account's /g online in the test guild.
const ONLINE_LIST: [&str; 10] = [
    "-----------------------------------------------------",
    "Guild Name: TEST Guild Pls Ignore",
    "",
    "                             -- Guild Master --",
    "[VIP+] KRISTIAAAAAAAAAN ●  ",
    "",
    "Total Members: 1",
    "Online Members: 1",
    "Offline Members: 0",
    "-----------------------------------------------------",
];

fn interaction(token: &str) -> Interaction {
    Interaction {
        id: NonZeroU64::new(500).unwrap(),
        token: token.into(),
    }
}

fn slash(name: &str, user: u64, token: &str) -> Event {
    slash_with_roles(name, user, token, &[])
}

fn slash_with_roles(name: &str, user: u64, token: &str, roles: &[u64]) -> Event {
    Event::SlashCommand(SlashCommand {
        interaction: interaction(token),
        name: name.into(),
        arguments: Vec::new(),
        channel: OTHER_CHANNEL,
        user: NonZeroU64::new(user).unwrap(),
        author: self::user("Alice"),
        roles: roles
            .iter()
            .map(|&role| NonZeroU64::new(role).unwrap())
            .collect(),
    })
}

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

// What a test core starts from: its settings, the state kept from an earlier run, or both.
trait Start {
    fn start(self) -> (Settings, Kept);
}

impl Start for Settings {
    fn start(self) -> (Settings, Kept) {
        (self, Kept::default())
    }
}

impl Start for Kept {
    fn start(self) -> (Settings, Kept) {
        (settings(), self)
    }
}

impl Start for (Settings, Kept) {
    fn start(self) -> (Settings, Kept) {
        self
    }
}

fn core_from(start: impl Start) -> Core {
    let (settings, kept) = start.start();
    Core::new(settings, kept)
}

// The adapter's report of a login, with the bridge account's UUID.
fn account_login(name: &str) -> Event {
    let uuid = match name {
        "KRISTIAAAAAAAAAN" => members_page::BRIDGE_ACCOUNT,
        _ => auto_links::uuid_for(name),
    };
    Event::BridgeAccount {
        name: name.into(),
        uuid,
    }
}

// Both connections are up, and the bridge account is known.
fn ready_core() -> (Core, Instant) {
    ready_core_with(settings())
}

// The player directory knows Steve, so his commands in the game run at once.
fn knows_steve() -> Kept {
    Kept {
        player_names: auto_links::directory_knows(&["Steve"]),
        ..Kept::default()
    }
}

fn ready_core_with(start: impl Start) -> (Core, Instant) {
    let (mut core, now) = connected_core_with(start);
    core.handle(Event::Connected(Side::Discord), now);
    core.handle(account_login("KRISTIAAAAAAAAAN"), now);
    (core, now)
}

fn feed_online_list(core: &mut Core, now: Instant) -> Vec<Action> {
    ONLINE_LIST
        .iter()
        .flat_map(|text| core.handle(line(text), now))
        .collect()
}

fn user(display_name: &str) -> DiscordUser {
    DiscordUser {
        display_name: display_name.into(),
        username: "alice".into(),
        bot: false,
    }
}

fn message(content: &str) -> DiscordMessage {
    DiscordMessage {
        id: MESSAGE_ID,
        channel: GUILD_CHANNEL,
        user: NonZeroU64::new(9).unwrap(),
        author: user("Alice"),
        roles: Vec::new(),
        content: content.into(),
        reply_to: None,
        sticker: false,
        attachments: Vec::new(),
        names: MentionNames::default(),
        server: NonZeroU64::new(77),
    }
}

fn discord(author: &str, content: &str) -> Event {
    Event::DiscordMessage(Box::new(DiscordMessage {
        author: user(author),
        ..message(content)
    }))
}

fn gc(text: &str) -> Action {
    Action::SendInGame(format!("gc {text}"))
}

fn limbo() -> Action {
    Action::SendInGame("limbo".into())
}

fn connected_core() -> (Core, Instant) {
    connected_core_with(settings())
}

// The bridge account went to Limbo and sent its online line, a second apart, so the
// next send goes out at once.
fn connected_core_with(start: impl Start) -> (Core, Instant) {
    let mut core = core_from(start);
    let start = Instant::now();
    core.handle(Event::Connected(Side::Minecraft), start);
    core.handle(Event::Tick, start + Duration::from_secs(1));
    (core, start + Duration::from_secs(2))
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

fn waiting(id: NonZeroU64) -> Action {
    Action::AddReaction {
        channel: GUILD_CHANNEL,
        message: id,
        emoji: "⏳",
    }
}

fn not_waiting(id: NonZeroU64) -> Action {
    Action::RemoveReaction {
        channel: GUILD_CHANNEL,
        message: id,
        emoji: "⏳",
    }
}

fn without_alerts(actions: Vec<Action>) -> Vec<Action> {
    actions
        .into_iter()
        .filter(|action| !matches!(action, Action::Alert { .. }))
        .collect()
}

fn without_sends(actions: Vec<Action>) -> Vec<Action> {
    actions
        .into_iter()
        .filter(|action| !matches!(action, Action::SendInGame(_)))
        .collect()
}

fn sends(actions: Vec<Action>) -> Vec<Action> {
    actions
        .into_iter()
        .filter(|action| matches!(action, Action::SendInGame(_)))
        .collect()
}

fn discord_with_id(id: u64, content: &str) -> Event {
    Event::DiscordMessage(Box::new(DiscordMessage {
        id: NonZeroU64::new(id).unwrap(),
        ..message(content)
    }))
}

fn rejected(id: NonZeroU64) -> Action {
    Action::AddReaction {
        channel: GUILD_CHANNEL,
        message: id,
        emoji: "❌",
    }
}

const REJECTIONS: [&str; 8] = [
    "You cannot say the same message twice!",
    "Advertising is against the rules. You will receive a punishment on the server if you attempt to advertise.",
    "We blocked your comment \"hi\" because it is not allowed!",
    "You are sending commands too fast! Please slow down.",
    "You don't have access to the officer chat!",
    "Your mute will expire in 6d 23h 59m",
    "You're currently guild muted for 59m 59s!",
    "You must be in a guild to use this command!",
];

fn censored(id: u64, emoji: &'static str) -> Action {
    Action::AddReaction {
        channel: GUILD_CHANNEL,
        message: NonZeroU64::new(id).unwrap(),
        emoji,
    }
}

fn online_line() -> Action {
    gc("The bridge is online.")
}

fn slash_in(channel: NonZeroU64, name: &str, argument: Option<&str>) -> Event {
    Event::SlashCommand(SlashCommand {
        interaction: interaction("t1"),
        name: name.into(),
        arguments: argument.into_iter().map(String::from).collect(),
        channel,
        user: NonZeroU64::new(7).unwrap(),
        author: user("Alice"),
        roles: vec![NonZeroU64::new(ADMIN_ROLE).unwrap()],
    })
}

// A guild notification card waits up to 5 seconds for the lookup of its player.
fn after_the_wait(core: &mut Core, event: Event, now: Instant) -> Vec<Action> {
    let mut actions = core.handle(event, now);
    actions.extend(core.handle(Event::Tick, now + Duration::from_secs(5)));
    actions
}

// The send queue lets one line out each second.
fn sends_over_time(core: &mut Core, actions: Vec<Action>, now: Instant) -> Vec<Action> {
    let mut sent = sends(actions);
    for second in 1..=5 {
        sent.extend(sends(
            core.handle(Event::Tick, now + Duration::from_secs(second)),
        ));
    }
    sent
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
        }),
    })
}

// Steve is a Member, and the officer role gives ranks up to Officer, so officers change his
// rank once read_ranks read the member list.
fn ranked_kept() -> Kept {
    let names = [
        (STEVE, "Steve"),
        (members_page::BRIDGE_ACCOUNT, "KRISTIAAAAAAAAAN"),
    ];
    Kept {
        player_names: names
            .into_iter()
            .map(|(uuid, name)| PlayerName {
                uuid,
                name: name.into(),
                at: wall(0),
            })
            .collect(),
        role_permissions: vec![RolePermissions {
            role: NonZeroU64::new(OFFICER_ROLE).unwrap(),
            commands: Vec::new(),
            rank_ceiling: Some("Officer".into()),
        }],
        ..Kept::default()
    }
}

fn read_ranks(core: &mut Core, now: Instant) {
    core.handle(slash("list", 9, "t0"), now);
    let list = members_page::list_of(vec![
        line("                             -- Guild Master --"),
        members_page::listed("[VIP+] KRISTIAAAAAAAAAN ●  ", &[true]),
        line(""),
        line("                             -- Officer --"),
        line(""),
        line("                             -- Member --"),
        members_page::listed("[VIP] Steve ●  ", &[true]),
    ]);
    members_page::feed(core, list, now);
}

// Like ready_core_with, after read_ranks, once the member list's request leaves room for the
// next line to the game.
fn ranked_core_with(start: impl Start) -> (Core, Instant) {
    let (mut core, now) = ready_core_with(start);
    read_ranks(&mut core, now);
    (core, now + Duration::from_secs(1))
}
