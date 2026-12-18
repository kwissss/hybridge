mod accounts;
mod anniversaries;
mod answer_style;
mod auto_link;
mod awaiting;
mod bans;
mod bans_page;
mod bridge_account;
mod calendar;
mod cards;
mod chat_line;
mod closed;
mod commands;
mod connection;
mod departures;
mod directory;
mod durations;
mod embeds;
mod events;
mod guild_api;
mod in_game;
mod inactivity;
mod join_cards;
mod joining;
mod last_seen;
mod limits;
mod links;
mod lookup_answers;
mod lookups;
mod member_card;
mod members_page;
mod motd;
mod motd_schedule;
mod mute_sync;
mod name_changes;
mod offers;
mod panel;
mod panel_areas;
mod panel_pages;
mod panel_view;
mod purge;
mod purge_page;
mod roles;
mod send_queue;
mod setting;
mod setting_fields;
mod setting_input;
mod stored_names;
mod suggestions;
mod to_discord;
mod to_game;
mod unhandled;
mod waitlist;
mod waitlist_page;

use crate::config::Source;
use std::collections::HashMap;
use std::num::NonZeroU64;
use std::time::{Duration, Instant, SystemTime};

pub use accounts::Link;
use accounts::Links;
pub use anniversaries::JoinDate;
use auto_link::AutoLinks;
pub use auto_link::Refusal;
use awaiting::{Awaiting, Waiter};
pub use bans::Ban;
use bans::Bans;
use bridge_account::BridgeAccount;
pub use cards::Card;
pub use chat_line::Chat;
use chat_line::{ChatLine, Rejection};
pub use closed::stop_reason;
use commands::Level;
pub use commands::approvals::PendingApproval;
use commands::moderation::Moderation;
use commands::online::OnlineList;
use commands::queries::Queries;
pub use commands::{Argument, Definition, Kind, all as all_commands};
use connection::Connections;
pub use departures::{Departure, Kick};
use directory::Directory;
pub use directory::PlayerName;
use embeds::{
    BATCH_WINDOW, Batch, GREEN, RED, YELLOW, alert, chat_embed, login_prompt, notice,
    notification_embed,
};
pub use embeds::{Embed, head, unix};
pub use events::{
    AccountState, Action, Attachment, Autocomplete, BUTTONS_IN_A_ROW, Button, ButtonPress,
    ChatText, DiscordMessage, DiscordUser, Event, FormField, Interaction, LinkEncoder,
    MemberSearch, MentionNames, ModalSubmit, PanelResponse, PostedEmbed, Relayed, Reply, Response,
    Side, SlashCommand,
};
pub use inactivity::InactivityNotice;
use join_cards::JoinCards;
use joining::Joining;
use last_seen::LastSeen;
pub use last_seen::Seen;
use limits::LimitUses;
pub use limits::{DailyLimit, LimitUse};
use lookups::Lookups;
pub use lookups::{ApiResponse, Fetch, Fetched, RateLimit, player_of};
use members_page::Members;
use motd::Motd;
pub use motd_schedule::MotdSchedule;
use mute_sync::Mutes;
pub use offers::Offer;
use panel::Panels;
pub use panel::{BotAccess, Change, PanelInput};
pub use panel_view::{Block, Panel, PanelButton, Select, Style};
pub use purge::StayConditions;
pub use roles::RoleSync;
use roles::Roster;
use send_queue::SendQueue;
pub use setting::{KEYS, Key, SettingValue};
pub use stored_names::{OldKind, OldRow};
use unhandled::Unhandled;
use waitlist::Waitlist;
pub use waitlist::WaitlistState;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Caller {
    Game(String),
    Discord(NonZeroU64),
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
    fn reply(self, embed: Embed, buttons: Vec<Button>) -> Action {
        Action::Reply {
            channel: self.channel,
            message: self.message,
            embed,
            buttons,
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

pub struct Settings {
    pub guild_channel: Option<NonZeroU64>,
    pub officer_channel: Option<NonZeroU64>,
    // Without their own channel, guild notifications go to the guild chat channel.
    pub notification_channel: Option<NonZeroU64>,
    pub notifications: bool,
    pub log_channel: Option<NonZeroU64>,
    pub link_encoder: LinkEncoder,
    pub filtered_words: Vec<String>,
    pub command_prefix: String,
    pub officer_roles: Vec<NonZeroU64>,
    pub admin_roles: Vec<NonZeroU64>,
    // Where each panel setting came from. A variable locks its setting in the panel.
    pub sources: Vec<(Key, Source)>,
    // Lookups need the admin's Hypixel API key.
    pub lookups: bool,
    // As the link store held them at start.
    pub links: Vec<Link>,
    // Auto-links that their members have not heard about, as the store held them.
    pub link_notices: Vec<Link>,
    // Removed links that auto-link does not make again, as the store held them.
    pub link_refusals: Vec<Refusal>,
    // Links guild members whose Hypixel profile names their Discord account.
    pub auto_link: bool,
    pub roles: RoleSync,
    // Game mutes of guild members by UUID as the store held them, with the time left.
    pub mutes: Vec<(String, Duration)>,
    // Links, link notices, link refusals, and mutes from before they held the UUID.
    pub old_rows: Vec<OldRow>,
    // The wall clock at the start, for the times in the change history.
    pub wall_start: SystemTime,
    // The latest setting changes, newest first, as the store held them.
    pub history: Vec<Change>,
    // The last seen time of each guild member, as the store held them.
    pub last_seen: Vec<Seen>,
    // As the store held them at start.
    pub bans: Vec<Ban>,
    // Accepts join requests from linked players who are not banned.
    pub auto_accept: bool,
    // The SkyBlock level that auto-accept asks for. 0 asks for none.
    pub min_level: u16,
    // The waitlist is open while it has a channel for its sign-up message.
    pub waitlist_channel: Option<NonZeroU64>,
    // As the store held it at start.
    pub waitlist: WaitlistState,
    // Sends the welcome message in guild chat when a player joins the guild.
    pub welcome: bool,
    // The welcome message, with {player} for the player's name.
    pub welcome_template: String,
    pub motd_schedule: Option<MotdSchedule>,
    pub inactivity_notices: Vec<InactivityNotice>,
    // The longest inactivity notice that a member can set.
    pub max_inactivity: Duration,
    // Each officer's kicks, mutes, and bans in 24 hours, or None for no limit.
    pub kick_limit: Option<u16>,
    pub mute_limit: Option<u16>,
    pub ban_limit: Option<u16>,
    pub limit_uses: Vec<LimitUse>,
    // The join date of each guild member, as the store held them.
    pub join_dates: Vec<JoinDate>,
    pub departures: Vec<Departure>,
    // Whether an officer's kick, ban, or demotion waits for a second officer.
    pub kick_approval: bool,
    pub ban_approval: bool,
    pub demote_approval: bool,
    pub pending_approvals: Vec<PendingApproval>,
    pub stay: StayConditions,
    // Mojang's answers for the player directory, as the store held them.
    pub player_names: Vec<PlayerName>,
}

// Hypixel publishes no chat rate limit, so this is a cautious guess.
pub const SEND_INTERVAL: Duration = Duration::from_secs(1);

pub struct Core {
    settings: Settings,
    connections: Connections,
    bridge_account: BridgeAccount,
    send_queue: SendQueue,
    batches: Vec<Batch>,
    // By the command's name.
    cooldowns: HashMap<(Caller, &'static str), Instant>,
    online_request: Option<OnlineRequest>,
    awaiting: Awaiting,
    started: Option<Instant>,
    // The reply to a confirmed /logout, which gets the login link too.
    logout_reply: Option<String>,
    lookups: Lookups,
    links: Links,
    auto_links: AutoLinks,
    roster: Roster,
    mutes: Mutes,
    moderation: Moderation,
    queries: Queries,
    panels: Panels,
    motd: Motd,
    last_seen: LastSeen,
    directory: Directory,
    members: Members,
    purge: purge::Purge,
    bans: Bans,
    joining: Joining,
    join_cards: JoinCards,
    waitlist: Waitlist,
    inactivity_notices: Vec<InactivityNotice>,
    limit_uses: LimitUses,
    join_dates: HashMap<String, JoinDate>,
    departures: Vec<Departure>,
    old_rows: Vec<OldRow>,
    unhandled: Unhandled,
}

impl Core {
    pub fn new(mut settings: Settings) -> Self {
        Self {
            links: Links::new(std::mem::take(&mut settings.links)),
            auto_links: AutoLinks::new(
                std::mem::take(&mut settings.link_notices),
                std::mem::take(&mut settings.link_refusals),
            ),
            roster: Roster::default(),
            mutes: Mutes::new(std::mem::take(&mut settings.mutes)),
            panels: Panels::new(std::mem::take(&mut settings.history)),
            last_seen: LastSeen::new(std::mem::take(&mut settings.last_seen)),
            directory: Directory::new(std::mem::take(&mut settings.player_names)),
            bans: Bans::new(std::mem::take(&mut settings.bans)),
            waitlist: Waitlist::new(std::mem::take(&mut settings.waitlist)),
            inactivity_notices: std::mem::take(&mut settings.inactivity_notices),
            motd: Motd::new(settings.motd_schedule.take()),
            limit_uses: LimitUses::new(std::mem::take(&mut settings.limit_uses)),
            join_dates: std::mem::take(&mut settings.join_dates)
                .into_iter()
                .map(|date| (date.uuid.clone(), date))
                .collect(),
            departures: std::mem::take(&mut settings.departures),
            old_rows: std::mem::take(&mut settings.old_rows),
            moderation: Moderation::new(std::mem::take(&mut settings.pending_approvals)),
            settings,
            connections: Connections::default(),
            bridge_account: BridgeAccount::default(),
            send_queue: SendQueue::default(),
            batches: Vec::new(),
            cooldowns: HashMap::new(),
            online_request: None,
            awaiting: Awaiting::default(),
            started: None,
            logout_reply: None,
            lookups: Lookups::default(),
            queries: Queries::default(),
            members: Members::default(),
            purge: purge::Purge::default(),
            joining: Joining::default(),
            join_cards: JoinCards::default(),
            unhandled: Unhandled::default(),
        }
    }

    pub fn handle(&mut self, event: Event, now: Instant) -> Vec<Action> {
        let first = self.started.is_none();
        if first {
            self.start_mutes(now);
        }
        self.started.get_or_insert(now);
        // Old answers of the player directory go before the event can read them.
        let mut actions = self.directory_tick(now);
        actions.extend(self.apply(event, now));
        if first {
            actions.extend(self.convert_stored_names(now));
            actions.extend(self.start_waitlist(now));
            actions.extend(self.end_kept_approvals());
        }
        actions.extend(self.connection_tick(now));
        for waiter in self.awaiting.expired(now) {
            actions.extend(match waiter {
                Waiter::Moderation => self.moderation_expired(),
                Waiter::Query => self.query_expired(now),
                Waiter::Online => self.online_expired(now),
                Waiter::Motd => self.motd_expired(),
                Waiter::Joining => self.joining_expired(),
            });
        }
        actions.extend(self.expired_confirmations(now));
        actions.extend(self.expired_approvals(now));
        actions.extend(self.expire_bans(now));
        actions.extend(self.expire_inactivity_notices(now));
        actions.extend(self.expire_join_requests(now));
        actions.extend(self.motd_schedule_tick(now));
        actions.extend(self.anniversaries_tick(now));
        actions.extend(self.unhandled.due(now));

        actions.extend(self.waitlist_tick(now));
        actions.extend(self.close_idle_panels(now));
        if self.roster_due(now) {
            self.query_roster();
        }
        let outcomes = self.lookups.tick(now);
        actions.extend(self.lookup_outcomes(outcomes, now));
        let (due, open): (Vec<Batch>, _) = std::mem::take(&mut self.batches)
            .into_iter()
            .partition(|batch| now.duration_since(batch.opened) >= BATCH_WINDOW);
        self.batches = open;
        actions.extend(due.into_iter().map(Batch::post));
        if self.connections.minecraft()
            && self.bridge_account.speak_check_due(now)
            && !self.send_queue.contains(ONLINE_LINE)
        {
            self.send_queue.push(ONLINE_LINE);
        }
        actions.extend(self.send_next(now));
        actions.extend(self.send_queue.waiting());
        self.address(&mut actions);
        self.head_uuids(&mut actions);
        actions
    }

    // The core knows the channels, so it addresses what the adapter posts for it.
    fn address(&self, actions: &mut [Action]) {
        for action in actions {
            match action {
                Action::Alert { channel, .. } | Action::Audit { channel, .. } => {
                    *channel = self.settings.log_channel;
                }
                Action::SyncRoles { channel, .. } | Action::FindMember { channel, .. } => {
                    *channel = self.settings.guild_channel;
                }
                _ => {}
            }
        }
    }

    fn apply(&mut self, event: Event, now: Instant) -> Vec<Action> {
        match event {
            Event::ChatLine(ChatText { text: line, colors }) => {
                // Each waiting guild command sees the line in the order it went out.
                for waiter in self.awaiting.order() {
                    match waiter {
                        Waiter::Query => {
                            if let Some(actions) = self.query_line(&line, &colors, now) {
                                return actions;
                            }
                        }
                        Waiter::Moderation => {
                            let (mut actions, officer) = self.moderation_reply(&line);
                            if !actions.is_empty() {
                                actions.extend(self.chat_line(line, &colors, officer, now));
                                return actions;
                            }
                        }
                        Waiter::Motd => {
                            if let Some(mut actions) = self.motd_reply(&line) {
                                actions.extend(self.chat_line(line, &colors, None, now));
                                return actions;
                            }
                        }
                        Waiter::Joining => {
                            if let Some(mut actions) = self.joining_reply(&line) {
                                actions.extend(self.chat_line(line, &colors, None, now));
                                return actions;
                            }
                        }
                        // The list and its frame lines reach the online list through chat_line.
                        Waiter::Online if commands::online::is_output(&line) => break,
                        Waiter::Online => {}
                    }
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
            Event::BridgeAccount(name) => {
                self.bridge_account.logged_in(name);
                vec![]
            }
            Event::Tick => vec![],
            Event::ButtonPress(press) => self.button_pressed(press, now),
            Event::ModalSubmit(submit) => self.modal_submitted(submit, now),
            Event::PanelInput(input) => self.panel_input(input, now),
            Event::BotAccess(access) => self.bot_access(access),
            Event::Fetched(fetched) if matches!(fetched.fetch, Fetch::Uuid(_) | Fetch::Name(_)) => {
                self.directory_fetched(fetched, now)
            }
            Event::Fetched(fetched) => {
                let key = self.lookups.key;
                let outcomes = self.lookups.fetched(fetched, now);
                let mut actions = self.lookup_outcomes(outcomes, now);
                if self.lookups.key != key {
                    actions.extend(self.redraw_panels(|_| true));
                }
                actions
            }
            Event::CheckKey if self.settings.lookups => {
                let outcomes = self.lookups.check_key(now);
                self.lookup_outcomes(outcomes, now)
            }
            Event::CheckKey => vec![],
            Event::Closed(reason) => self.closed(&reason),
            Event::Problem(problem) => vec![Action::alert(alert(problem, RED))],
            Event::LoginPrompt(link) => {
                let mut actions = vec![Action::alert(login_prompt(&link))];
                if let Some(token) = self.logout_reply.take() {
                    let text = format!("Open {link} and log in with the bridge account.");
                    actions.push(Action::EditResponse {
                        token,
                        embed: commands::result_embed(commands::guild::LOGOUT.title, &text, YELLOW),
                    });
                }
                actions
            }
            Event::ShuttingDown => {
                let mut actions =
                    vec![Action::alert(alert("Hybridge is stopping.".into(), YELLOW))];
                actions.extend(self.batches.drain(..).map(Batch::post));
                actions.extend(self.send_queue.drop_all());
                if self.connections.ready() {
                    actions.extend(self.notice(OFFLINE, RED));
                }
                actions
            }
            Event::DiscordMessage(message) => self.discord_message(*message, now),
            Event::MemberFound { username, search } => self.member_found(&username, search, now),
            Event::DirectMessageFailed(link) => self.link_notice_failed(link),
            Event::SignUpPosted { channel, message } => self.sign_up_posted(channel, message, now),
            Event::JoinRequestPosted { player, message } => {
                self.join_request_posted(&player, message)
            }
            Event::ApprovalRequestPosted { request, message } => {
                self.approval_posted(request, message)
            }
            Event::DirectMessageSent { member, message } => {
                self.offer_dm_sent(member, message, now)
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
            Chat::Guild => self.settings.guild_channel,
            Chat::Officer => self.settings.officer_channel,
        }
    }
}

#[cfg(test)]
mod tests;
