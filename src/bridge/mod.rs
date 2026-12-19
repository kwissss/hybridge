mod access_page;
mod accounts;
mod anniversaries;
mod answer_style;
mod audit_entries;
mod auto_link;
mod auto_rank_levels;
mod auto_ranks;
mod auto_ranks_page;
mod bans;
mod bans_page;
mod bridge_account;
mod calendar;
mod cards;
mod chat_authors;
mod chat_line;
mod chat_posts;
mod closed;
mod commands;
mod components;
mod config_change;
mod connection;
mod departures;
mod directory;
mod directory_answers;
mod disabled;
mod discord_access;
mod durations;
mod events;
mod fetch_queue;
mod game_permissions;
mod guild_api;
mod guild_data;
mod guild_notifications;
mod guild_ranks;
mod head_emojis;
mod hypixel_answers;
mod hypixel_news;
mod in_game;
mod inactivity;
mod invites;
mod join_cards;
mod joining;
mod joining_page;
mod kept;
mod last_seen;
mod limits;
mod links;
mod list_announcements;
mod login_notices;
mod lookup_answers;
mod lookups;
mod member_card;
mod member_facts;
mod member_list;
mod members_page;
mod motd;
mod motd_schedule;
mod mute_sync;
mod name_changes;
mod offers;
mod officer_actions;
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
mod rank_limits;
mod rank_picker;
mod rank_reach;
mod roles;
mod routes;
mod runner;
mod send_queue;
mod setting;
mod setting_controls;
mod setting_fields;
mod setting_spec;
mod setting_value;
mod settings_pages;
mod setup;
mod suggestions;
mod to_discord;
mod to_game;
mod topic_pages;
mod unhandled;
mod waitlist;
mod writes;

use std::collections::HashMap;
use std::num::NonZeroU64;
use std::time::{Duration, Instant};

pub use accounts::Link;
use accounts::Links;
pub use anniversaries::JoinDate;
use anniversaries::JoinDates;
use auto_link::AutoLinks;
pub use auto_link::Refusal;
use auto_ranks::AutoRanks;
pub use auto_ranks::RankRule;
pub use bans::Ban;
use bans::Bans;
use bridge_account::BridgeAccount;
pub use cards::{Card, CardHead};
use cards::{GREEN, RED, YELLOW, alert, login_prompt, notice, notification};
pub use cards::{head, unix};
use chat_authors::ChatAuthors;
pub use chat_line::Chat;
use chat_line::{ChatLine, Rejection};
pub use chat_posts::{AsPlayer, ChatEmbed, ChatPost, ChatStyle, RelayedLines};
use chat_posts::{ChatPosts, NO_RANK_COLOR, RelayLine};
pub use closed::stop_reason;
use commands::Level;
pub use commands::approvals::PendingApproval;
use commands::moderation::Moderation;
use commands::online::OnlineList;
pub use commands::{Argument, Definition, Kind, all as all_commands};
pub use components::BUTTONS_IN_A_ROW;
use connection::Connections;
use departures::Departures;
pub use departures::{Departure, Kick};
pub use directory::PlayerName;
use directory::{Directory, Player};
pub use discord_access::BotAccess;
use discord_access::DiscordAccess;
pub use events::{
    AccountState, Action, Attachment, Autocomplete, BridgePost, Button, ButtonPress, ChatText,
    DiscordMessage, DiscordUser, Event, FormField, Interaction, LinkEncoder, MemberRoles,
    MemberSearch, MentionNames, ModalSubmit, PanelResponse, PostedEmbed, Relayed, Reply, Response,
    Side, SlashCommand,
};
use fetch_queue::FetchQueue;
pub use fetch_queue::{ApiResponse, Fetch, Fetched, RateLimit, Source};
use game_permissions::GameRefusals;
use guild_data::GuildData;
use guild_notifications::GuildNotifications;
pub use guild_ranks::Rank;
pub use head_emojis::HeadEmoji;
use head_emojis::HeadEmojis;
use hypixel_news::HypixelNews;
pub use inactivity::InactivityNotice;
use inactivity::InactivityNotices;
pub use invites::Invite;
use invites::Invites;
use join_cards::JoinCards;
use joining::Joining;
pub use kept::{Kept, Part};
use last_seen::LastSeen;
pub use last_seen::Seen;
use limits::LimitUses;
pub use limits::{DailyLimit, LimitUse};
use login_notices::LoginNoticeState;
pub use login_notices::LoginNotices;
use lookup_answers::LookupCommands;
use lookups::Lookups;
use member_list::MemberList;
use members_page::Members;
use motd::Motd;
pub use motd_schedule::MotdSchedule;
use mute_sync::Mutes;
pub use offers::Offer;
use panel::Panels;
pub use panel::{Change, PanelInput};
pub use panel_pages::config_areas;
pub use panel_view::{Block, Panel, PanelButton, Select, Style};
use permissions::Permissions;
pub use permissions::RolePermissions;
pub use player_uuid::PlayerUuid;
use posts::Posts;
pub use posts::{Post, PostTag};
use rank_limits::RankWaits;
use roles::RoleSync;
use runner::Runner;
use send_queue::SendQueue;
pub use setting::{KEYS, Key, SettingValue, Settings};
use unhandled::Unhandled;
use waitlist::Waitlist;
pub use waitlist::WaitlistState;

enum Caller {
    // After the player directory named the author of the chat line.
    Game(Player),
    Discord(NonZeroU64),
}

// Whose cooldown a command starts. A player's is kept by UUID, so a name change keeps it.
#[derive(PartialEq, Eq, Hash)]
enum CooldownOwner {
    Member(NonZeroU64),
    Player(PlayerUuid),
}

enum Requester {
    Game(Chat),
    // A member command from a bridge channel also answers in the paired chat.
    Slash(Interaction, Option<Chat>),
}

const ONLINE_QUERY: &str = "g online";
// Hypixel's answer to this line shows at once whether the bridge account can speak.
const ONLINE_LINE: &str = "gc The bridge is online.";

struct OnlineRequest {
    requesters: Vec<(Requester, commands::online::OnlineOptions)>,
    list: OnlineList,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MessageRef {
    pub channel: NonZeroU64,
    pub message: NonZeroU64,
}

impl MessageRef {
    fn reply(self, card: Card) -> Action {
        Action::Reply {
            channel: self.channel,
            message: self.message,
            card,
        }
    }

    fn react(self, emoji: &'static str) -> Action {
        Action::AddReaction {
            channel: self.channel,
            message: self.message,
            emoji,
        }
    }

    fn unreact(self, emoji: &'static str) -> Action {
        Action::RemoveReaction {
            channel: self.channel,
            message: self.message,
            emoji,
        }
    }
}

const ONLINE: &str = "The bridge is online.";
const OFFLINE: &str = "The bridge is offline.";

const REJECTED: &str = "❌";

// Hypixel publishes no chat rate limit, so this is a cautious guess.
pub const SEND_INTERVAL: Duration = Duration::from_secs(1);

pub struct Core {
    settings: Settings,
    connections: Connections,
    bridge_account: BridgeAccount,
    send_queue: SendQueue,
    chat_posts: ChatPosts,
    chat_authors: ChatAuthors,
    // By the command's name.
    cooldowns: HashMap<(CooldownOwner, &'static str), Instant>,
    online_request: Option<OnlineRequest>,
    runner: Runner,
    started: Option<Instant>,
    // The reply to a confirmed /logout, which gets the login link too.
    logout_reply: Option<String>,
    fetches: FetchQueue,
    lookups: Lookups,
    lookup_commands: LookupCommands,
    links: Links,
    auto_links: AutoLinks,
    member_list: MemberList,
    role_sync: RoleSync,
    mutes: Mutes,
    moderation: Moderation,
    panels: Panels,
    discord_access: DiscordAccess,
    motd: Motd,
    last_seen: LastSeen,
    directory: Directory,
    members: Members,
    guild_data: GuildData,
    purge: purge::Purge,
    auto_ranks: AutoRanks,
    bans: Bans,
    joining: Joining,
    invites: Invites,
    join_cards: JoinCards,
    posts: Posts,
    login_notices: LoginNoticeState,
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
    // The last write to the database failed.
    writes_failing: bool,
    game_refusals: GameRefusals,
}

impl Core {
    pub fn new(settings: Settings, kept: Kept) -> Self {
        let Kept {
            links,
            link_notices,
            link_refusals,
            mutes,
            last_seen,
            bans,
            waitlist,
            motd_schedule,
            inactivity_notices,
            limit_uses,
            join_dates,
            departures,
            pending_approvals,
            player_names,
            role_permissions,
            given_join_roles,
            rank_rules,
            last_rank_run,
            invites,
            skyblock_version,
            history,
        } = kept;
        Self {
            links: Links::new(links),
            auto_links: AutoLinks::new(link_notices, link_refusals),
            member_list: MemberList::default(),
            role_sync: RoleSync::new(given_join_roles),
            mutes: Mutes::new(mutes),
            panels: Panels::new(history),
            discord_access: DiscordAccess::default(),
            last_seen: LastSeen::new(last_seen),
            directory: Directory::new(player_names),
            bans: Bans::new(bans),
            waitlist: Waitlist::new(waitlist),
            inactivity_notices: InactivityNotices::new(inactivity_notices),
            motd: Motd::new(motd_schedule),
            limit_uses: LimitUses::new(limit_uses),
            permissions: Permissions::new(role_permissions),
            rank_waits: RankWaits::default(),
            join_dates: JoinDates::new(join_dates),
            departures: Departures::new(departures),
            notifications: GuildNotifications::default(),
            moderation: Moderation::new(pending_approvals),
            settings,
            connections: Connections::default(),
            bridge_account: BridgeAccount::default(),
            send_queue: SendQueue::default(),
            chat_posts: ChatPosts::default(),
            chat_authors: ChatAuthors::default(),
            cooldowns: HashMap::new(),
            online_request: None,
            runner: Runner::default(),
            started: None,
            logout_reply: None,
            fetches: FetchQueue::default(),
            lookups: Lookups::default(),
            lookup_commands: LookupCommands::default(),
            members: Members::default(),
            guild_data: GuildData::default(),
            purge: purge::Purge::default(),
            auto_ranks: AutoRanks::new(rank_rules, last_rank_run),
            joining: Joining::default(),
            invites: Invites::new(invites),
            join_cards: JoinCards::default(),
            posts: Posts::default(),
            login_notices: LoginNoticeState::default(),
            unhandled: Unhandled::default(),
            news: HypixelNews::new(skyblock_version),
            head_emojis: HeadEmojis::default(),
            writes_failing: false,
            game_refusals: GameRefusals::default(),
        }
    }

    pub fn handle(&mut self, event: Event, now: Instant) -> Vec<Action> {
        let stopping = event == Event::ShuttingDown;
        let first = self.started.is_none();
        if first {
            self.start_mutes(now);
            self.start_invites(now);
        }
        self.started.get_or_insert(now);
        // Old answers of the player directory go before the event can read them.
        self.directory_tick(now);
        if first {
            self.forget_unused_names();
        }
        let mut actions = self.fetch_tick(now);
        // A refusal from a day ago goes before the event, such as a panel, can show it.
        actions.extend(self.game_refusals_tick(now));
        actions.extend(self.apply(event, now));
        if first {
            actions.extend(self.start_waitlist(now));
            actions.extend(self.end_kept_approvals());
        }
        actions.extend(self.connection_tick(now));
        actions.extend(self.in_flight_expired(now));
        actions.extend(self.expired_confirmations(now));
        actions.extend(self.expired_approvals(now));
        actions.extend(self.expire_bans(now));
        actions.extend(self.expire_inactivity_notices(now));
        actions.extend(self.expire_join_requests(now));
        actions.extend(self.motd_schedule_tick(now));
        actions.extend(self.anniversaries_tick(now));
        actions.extend(self.auto_ranks_tick(now));
        actions.extend(self.news_tick(now));
        actions.extend(self.unhandled.due(now));

        actions.extend(self.waitlist_tick(now));
        actions.extend(self.close_idle_panels(now));
        self.member_list_tick(now);
        actions.extend(self.post_due_batches(now));
        if self.connections.minecraft()
            && self.bridge_account.speak_check_due(now)
            && !self.send_queue.contains(ONLINE_LINE)
        {
            self.send_queue.push(ONLINE_LINE);
        }
        actions.extend(self.send_next(now));
        actions.extend(self.send_queue.waiting());
        actions.extend(self.redraw_changed_panels(now));
        self.address(&mut actions, now);
        self.place_head_emojis(actions, stopping, now)
    }

    // The core knows the channels, so it addresses what the adapter posts for it, and it
    // stamps the time on the footer of each audit entry.
    fn address(&self, actions: &mut [Action], now: Instant) {
        for action in actions {
            match action {
                Action::Alert { channel, .. } => {
                    *channel = self.access().log_channel();
                }
                Action::Audit { channel, card } => {
                    *channel = self.access().log_channel();
                    card.stamp(self.wall_time(now));
                }
                Action::SyncRoles { channel, .. }
                | Action::ReadMemberRoles { channel, .. }
                | Action::FindMember { channel, .. } => {
                    *channel = self.settings.guild_channel();
                }
                _ => {}
            }
        }
    }

    fn apply(&mut self, event: Event, now: Instant) -> Vec<Action> {
        match event {
            Event::ChatLine(ChatText { text: line, colors }) => {
                if let Some(actions) = self.in_flight_line(&line, &colors, now) {
                    return actions;
                }
                if chat_line::parse(&line).is_none() {
                    return self.unhandled.came(line, now).into_iter().collect();
                }
                self.chat_line(line, &colors, None, now)
            }
            Event::SlashCommand(command) => self.slash_command(command, now),
            Event::Autocomplete(request) => self.suggest(request),
            Event::Connected(side) => self.set_connection(side, true, now),
            Event::Disconnected(side) => self.set_connection(side, false, now),
            Event::BridgeAccount { name, uuid } => {
                self.bridge_account.logged_in(name, uuid);
                vec![]
            }
            Event::Tick => vec![],
            Event::ButtonPress(press) => self.button_pressed(press, now),
            Event::ModalSubmit(submit) => self.modal_submitted(submit, now),
            Event::PanelInput(input) => {
                let started = self.config_used(input.server, now);
                let mut actions = self.panel_input(input, now);
                actions.extend(started);
                actions
            }
            Event::BotAccess { server, access } => self.bot_access(server, access, now),
            Event::Fetched(fetched) => self.fetched(fetched, now),
            Event::CheckKey if self.settings.lookups() => {
                let outcomes = self.lookups.check_key();
                self.hypixel_outcomes(outcomes, now)
            }
            Event::CheckKey => vec![],
            Event::Closed(reason) => self.closed(&reason),
            Event::Problem(problem) => vec![Action::alert(alert(problem, RED))],
            Event::LoginPrompt(link) => {
                let mut actions = vec![Action::alert(login_prompt(&link))];
                self.bridge_account.prompted(link.clone());
                if let Some(token) = self.logout_reply.take() {
                    let text = format!("Open {link} and log in with the bridge account.");
                    actions.push(Action::EditResponse {
                        token,
                        card: Card::titled(commands::guild::LOGOUT.title, &text, YELLOW),
                    });
                }
                actions
            }
            Event::ShuttingDown => {
                let mut actions =
                    vec![Action::alert(alert("Hybridge is stopping.".into(), YELLOW))];
                actions.extend(self.close_all_panels());
                actions.extend(self.post_all_batches());
                actions.extend(self.send_queue.drop_all());
                if self.connections.ready() {
                    actions.extend(self.notice(OFFLINE, RED));
                }
                actions
            }
            Event::DiscordMessage(message) => self.discord_message(*message, now),
            Event::MemberFound { username, search } => self.member_found(&username, search, now),
            Event::DirectMessageFailed(link) => self.link_notice_failed(link),
            Event::MemberRoles { member, roles } => self.member_roles_read(member, roles),
            Event::NicknameRefused(member) => {
                self.nickname_refused(member);
                vec![]
            }
            Event::Posted { tag, message } => self.posted(tag, message, now),
            Event::WebhookRefused(tag) => self.post_refused(tag, now),
            Event::Written(result) => self.written(result),
            Event::HeadEmojis(emojis) => {
                self.head_emojis_listed(emojis);
                vec![]
            }
            Event::HeadEmojiUploaded { uuid, emoji } => {
                self.head_emoji_uploaded(uuid, emoji);
                vec![]
            }
        }
    }

    fn chat_of(&self, channel: NonZeroU64) -> Option<Chat> {
        [Chat::Guild, Chat::Officer]
            .into_iter()
            .find(|&chat| self.bridge_channel(chat) == Some(channel))
    }

    fn bridge_channel(&self, chat: Chat) -> Option<NonZeroU64> {
        match chat {
            Chat::Guild => self.access().guild_channel(),
            Chat::Officer => self.access().officer_channel(),
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
