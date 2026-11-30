mod accounts;
mod chat_line;
mod commands;
mod confirmations;
mod embeds;
mod in_game;
mod links;
mod lookups;
mod moderation;
mod mute_sync;
mod online;
mod queries;
mod replies;
mod roles;

use std::collections::{HashMap, HashSet, VecDeque};
use std::num::NonZeroU64;
use std::time::{Duration, Instant};

pub use accounts::Link;
use accounts::Links;
use chat_line::{Chat, ChatLine, ListLine, Rejection};
pub use commands::{Argument, DEFINITIONS as COMMANDS, Definition};
use commands::{Command, Level};
pub use embeds::Embed;
use embeds::{
    BATCH_WINDOW, Batch, GREEN, RED, YELLOW, activity_embed, alert, chat_embed, login_prompt,
    notice,
};
use lookups::Lookups;
pub use lookups::{ApiResponse, Fetch, Fetched, RateLimit};
use moderation::Moderation;
use mute_sync::Mutes;
use online::OnlineList;
use queries::Queries;
pub use roles::RoleSync;
use roles::Roster;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Side {
    Minecraft,
    Discord,
}

#[derive(Debug, PartialEq)]
pub enum Event {
    ChatLine(ChatText),
    Connected(Side),
    Disconnected(Side),
    BridgeAccount(String),
    Tick,
    ShuttingDown,
    // Something an operator needs to know, such as a kick reason or a login error.
    Problem(String),
    LoginPrompt(String),
    DiscordMessage(Box<DiscordMessage>),
    SlashCommand(SlashCommand),
    ButtonPress(ButtonPress),
    ModalSubmit(ModalSubmit),
    Fetched(Fetched),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Interaction {
    pub id: NonZeroU64,
    pub token: String,
}

#[derive(Debug, PartialEq)]
pub struct SlashCommand {
    pub interaction: Interaction,
    pub name: String,
    // In the order of the command's definition.
    pub arguments: Vec<String>,
    pub channel: NonZeroU64,
    pub user: NonZeroU64,
    pub author: DiscordUser,
    pub roles: Vec<NonZeroU64>,
}

#[derive(Debug, PartialEq)]
pub struct ButtonPress {
    pub interaction: Interaction,
    pub button: String,
    pub user: NonZeroU64,
    pub author: DiscordUser,
    pub roles: Vec<NonZeroU64>,
}

#[derive(Debug, PartialEq)]
pub struct ModalSubmit {
    pub interaction: Interaction,
    pub modal: String,
    // What the member typed into the modal's one text field.
    pub value: String,
}

#[derive(Debug, PartialEq)]
pub enum Response {
    // Discord shows "thinking" until EditResponse replaces it.
    Deferred {
        ephemeral: bool,
    },
    Embed {
        embed: Embed,
        ephemeral: bool,
    },
    // Only the member who ran the command sees the buttons.
    Buttons {
        embed: Embed,
        buttons: Vec<Button>,
    },
    // Replaces the message of a pressed button, and removes its buttons.
    Update {
        embed: Embed,
    },
    // A form with one text field, shown to the member who pressed a button.
    Modal {
        id: String,
        title: String,
        label: String,
        description: String,
    },
}

#[derive(Debug, PartialEq)]
pub struct Button {
    pub id: String,
    pub label: &'static str,
    pub danger: bool,
}

// A chat line as the game shows it: the text, and the colors that start at
// byte offsets in it.
#[derive(Debug, PartialEq)]
pub struct ChatText {
    pub text: String,
    pub colors: Vec<(usize, u32)>,
}

#[derive(Debug, PartialEq)]
pub struct DiscordMessage {
    pub id: NonZeroU64,
    pub channel: NonZeroU64,
    pub user: NonZeroU64,
    pub author: DiscordUser,
    pub content: String,
    pub reply_to: Option<Reply>,
    pub sticker: bool,
    pub attachments: Vec<Attachment>,
    pub names: MentionNames,
}

#[derive(Debug, PartialEq)]
pub struct Attachment {
    pub url: String,
    pub content_type: Option<String>,
}

#[derive(Debug, PartialEq)]
pub struct DiscordUser {
    pub display_name: String,
    pub username: String,
    pub bot: bool,
}

#[derive(Debug, PartialEq)]
pub struct Reply {
    pub author: DiscordUser,
    // The embeds of the post, when the bridge itself posted it.
    pub bridge_post: Option<Vec<PostedEmbed>>,
}

#[derive(Debug, PartialEq)]
pub struct PostedEmbed {
    pub author: String,
    pub icon_url: Option<String>,
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct MentionNames {
    pub users: HashMap<u64, String>,
    pub roles: HashMap<u64, String>,
    pub channels: HashMap<u64, String>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LinkEncoder {
    Pridge,
    Placeholder,
}

#[derive(Debug, PartialEq)]
pub enum Action {
    PostEmbeds {
        channel: NonZeroU64,
        embeds: Vec<Embed>,
    },
    SetReadiness(bool),
    SendInGame(String),
    // An embed that answers one Discord message, as a Discord reply to it.
    Reply {
        channel: NonZeroU64,
        message: NonZeroU64,
        embed: Embed,
        buttons: Vec<Button>,
    },
    AddReaction {
        channel: NonZeroU64,
        message: NonZeroU64,
        emoji: &'static str,
    },
    RemoveReaction {
        channel: NonZeroU64,
        message: NonZeroU64,
        emoji: &'static str,
    },
    Alert(Embed),
    Audit(Embed),
    // The links changed, so the link store gets written.
    SaveLinks(Vec<Link>),
    // The game mutes changed, so the store gets them with the time left on each.
    SaveMutes(Vec<(String, Duration)>),
    // Gives a member the roles in `add`, takes the roles in `remove`, and sets the nickname.
    SyncRoles {
        member: NonZeroU64,
        add: Vec<NonZeroU64>,
        remove: Vec<NonZeroU64>,
        nickname: Option<String>,
    },
    PostButtons {
        channel: NonZeroU64,
        embed: Embed,
        buttons: Vec<Button>,
    },
    SetAccountState(AccountState),
    Respond {
        interaction: Interaction,
        response: Response,
    },
    EditResponse {
        token: String,
        embed: Embed,
    },
    // Replaces a deferred reply with an embed and buttons.
    EditButtons {
        token: String,
        embed: Embed,
        buttons: Vec<Button>,
    },
    // Another message after the reply to a slash command, as public as the reply.
    FollowUp {
        token: String,
        embed: Embed,
    },
    ReconnectMinecraft,
    // Log the bridge account out and start a new Microsoft login.
    Logout,
    Fetch(Fetch),
}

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

// Hypixel answers /g online at once, so a longer wait means no answer.
const ONLINE_TIMEOUT: Duration = Duration::from_secs(10);
const ONLINE_QUERY: &str = "g online";
// Hypixel's answer to this line shows at once whether the bridge account can speak.
const ONLINE_LINE: &str = "gc The bridge is online.";

struct OnlineRequest {
    // Set once the query goes out, so time in the send queue does not count.
    deadline: Option<Instant>,
    requesters: Vec<(Requester, online::OnlineOptions)>,
    list: OnlineList,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AccountState {
    Speaking,
    Muted,
    OutsideGuild,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct MessageRef {
    channel: NonZeroU64,
    message: NonZeroU64,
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
const RECONNECTING: &str = "The bridge is reconnecting.";
const RECONNECT_GRACE: Duration = Duration::from_secs(60);
// Discord closes gateway sessions now and then and the session resumes within a second, so
// only a longer outage reaches the operators.
const DISCORD_ALERT_DELAY: Duration = Duration::from_secs(30);

const WAITING: &str = "⏳";
const REJECTED: &str = "❌";
// Playful feedback that part of a message was censored. The message ID picks one,
// so the core stays deterministic.
// The game got only the start of a long message.
const CUT: &str = "✂️";
const CENSORED: [&str; 9] = ["🫢", "🤐", "😳", "🧼", "👀", "🚨", "🤬", "🙅", "🪤"];

struct Outgoing {
    text: String,
    origin: Option<MessageRef>,
    last_part: bool,
}

pub struct Settings {
    pub guild_channel: Option<NonZeroU64>,
    pub officer_channel: Option<NonZeroU64>,
    pub activity_channel: Option<NonZeroU64>,
    pub admin_channel: Option<NonZeroU64>,
    pub link_encoder: LinkEncoder,
    pub blocked_words: Vec<String>,
    pub command_prefix: String,
    pub officer_roles: Vec<NonZeroU64>,
    pub operator_roles: Vec<NonZeroU64>,
    pub settings_rows: Vec<(String, String, String)>,
    // Lookups need the operator's Hypixel API key.
    pub lookups: bool,
    // As the link store held them at start.
    pub links: Vec<Link>,
    pub roles: RoleSync,
    // Game mutes of guild members as the store held them, with the time left.
    pub mutes: Vec<(String, Duration)>,
}

// Hypixel publishes no chat rate limit, so this is a cautious guess.
pub const SEND_INTERVAL: Duration = Duration::from_secs(1);
// A mute can end without a line in chat, so a bridge account that cannot speak
// writes the online line again after this long.
const SPEAK_CHECK_INTERVAL: Duration = Duration::from_secs(300);

pub struct Core {
    settings: Settings,
    minecraft_up: bool,
    discord_up: bool,
    bridge_account: Option<String>,
    send_queue: VecDeque<Outgoing>,
    last_send: Option<Instant>,
    just_queued: Option<MessageRef>,
    waiting: HashSet<MessageRef>,
    in_flight: Option<MessageRef>,
    // None until Hypixel shows how the bridge account stands.
    account_state: Option<AccountState>,
    batches: Vec<Batch>,
    cooldowns: HashMap<(Caller, Command), Instant>,
    online_request: Option<OnlineRequest>,
    // Learned from the guild's online list.
    guild_name: Option<String>,
    started: Option<Instant>,
    // Set by /reconnect, so members see a planned reconnect instead of an outage.
    reconnecting: bool,
    // A planned reconnect that takes longer than this becomes an outage for members.
    reconnect_deadline: Option<Instant>,
    // The reply to a confirmed /logout, which gets the login link too.
    logout_reply: Option<String>,
    discord_down_since: Option<Instant>,
    discord_down_alerted: bool,
    // The last notice that members saw in the guild bridge channel said the bridge is online.
    announced_online: bool,
    online_line_in_flight: bool,
    next_speak_check: Option<Instant>,
    lookups: Lookups,
    links: Links,
    roster: Roster,
    mutes: Mutes,
    moderation: Moderation,
    queries: Queries,
}

impl Core {
    pub fn new(mut settings: Settings) -> Self {
        Self {
            links: Links::new(std::mem::take(&mut settings.links)),
            roster: Roster::default(),
            mutes: Mutes::new(std::mem::take(&mut settings.mutes)),
            settings,
            minecraft_up: false,
            discord_up: false,
            bridge_account: None,
            send_queue: VecDeque::new(),
            last_send: None,
            just_queued: None,
            waiting: HashSet::new(),
            in_flight: None,
            account_state: None,
            batches: Vec::new(),
            cooldowns: HashMap::new(),
            online_request: None,
            guild_name: None,
            started: None,
            reconnecting: false,
            reconnect_deadline: None,
            logout_reply: None,
            discord_down_since: None,
            discord_down_alerted: false,
            announced_online: false,
            online_line_in_flight: false,
            next_speak_check: None,
            lookups: Lookups::default(),
            moderation: Moderation::default(),
            queries: Queries::default(),
        }
    }

    pub fn handle(&mut self, event: Event, now: Instant) -> Vec<Action> {
        if self.started.is_none() {
            self.start_mutes(now);
        }
        self.started.get_or_insert(now);
        let mut actions = self.apply(event, now);
        if self
            .reconnect_deadline
            .take_if(|deadline| now >= *deadline)
            .is_some()
            && !self.minecraft_up
            && self.discord_up
        {
            actions.extend(self.notice(OFFLINE, RED));
        }
        if !self.discord_down_alerted
            && self
                .discord_down_since
                .is_some_and(|since| now.duration_since(since) >= DISCORD_ALERT_DELAY)
        {
            self.discord_down_alerted = true;
            actions.push(Action::Alert(alert(
                "Disconnected from Discord.".into(),
                RED,
            )));
        }
        if let Some(request) = self
            .online_request
            .take_if(|request| request.deadline.is_some_and(|deadline| now >= deadline))
        {
            for (requester, _) in request.requesters {
                actions.extend(self.fail_online(requester, "Hypixel did not answer.", true, now));
            }
        }
        actions.extend(self.moderation_timeouts(now));
        actions.extend(self.query_timeouts(now));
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
        if self.minecraft_up
            && self
                .next_speak_check
                .take_if(|check| now >= *check)
                .is_some()
            && !self.send_queue.iter().any(|out| out.text == ONLINE_LINE)
        {
            self.send_queue.push_back(Outgoing {
                text: ONLINE_LINE.into(),
                origin: None,
                last_part: true,
            });
        }
        actions.extend(self.send_next(now));
        if let Some(just_queued) = self.just_queued.take()
            && self
                .send_queue
                .iter()
                .any(|out| out.origin == Some(just_queued))
        {
            self.waiting.insert(just_queued);
            actions.push(just_queued.react(WAITING));
        }
        actions
    }

    fn apply(&mut self, event: Event, now: Instant) -> Vec<Action> {
        match event {
            Event::ChatLine(ChatText { text: line, colors }) => {
                if let Some(actions) = self.query_line(&line, now) {
                    return actions;
                }
                let (mut actions, officer) = self.moderation_reply(&line);
                actions.extend(self.chat_line(line, &colors, officer, now));
                actions
            }
            Event::SlashCommand(SlashCommand {
                interaction,
                name,
                arguments,
                channel,
                user,
                author,
                roles,
            }) => {
                let refusal = |title: &str, text: String| {
                    vec![Action::Respond {
                        interaction: interaction.clone(),
                        response: Response::Embed {
                            embed: commands::failure_embed(title, &text),
                            ephemeral: true,
                        },
                    }]
                };
                let Some(definition) = commands::find(&name) else {
                    return refusal(
                        "Unknown command",
                        format!("Hybridge has no /{name} command."),
                    );
                };
                let level = self.level_of(&roles);
                if level < definition.level {
                    let text = format!("Only {} can use /{name}.", definition.level.members());
                    let mut actions = refusal("Not allowed", text.clone());
                    if definition.kind == commands::Kind::GuildCommand {
                        actions.push(Action::Audit(commands::audit_embed(
                            definition.title,
                            user,
                            &commands::written(definition, &arguments),
                            &text,
                            RED,
                        )));
                    }
                    return actions;
                }
                // Linking is about the member's own accounts, so it never shows in the game.
                if definition.command == Command::Link {
                    return match arguments
                        .into_iter()
                        .next()
                        .filter(|player| !player.is_empty())
                    {
                        Some(player) => self.start_profile_link(
                            user,
                            &author.username,
                            player,
                            interaction,
                            now,
                        ),
                        None => self.start_link(user, interaction, now),
                    };
                }
                if definition.command == Command::Unlink {
                    let player = arguments
                        .into_iter()
                        .next()
                        .filter(|player| !player.is_empty());
                    return self.unlink(user, level, player, interaction);
                }
                if definition.kind == commands::Kind::GuildCommand {
                    return self.start_moderation(
                        definition,
                        arguments,
                        user,
                        &author,
                        interaction,
                        now,
                    );
                }
                let argument = arguments.first().cloned();
                let caller = Caller::Discord(user);
                let chat = self.chat_of(channel).filter(|_| {
                    definition.level == Level::Everyone
                        && definition.kind == commands::Kind::Member
                        && self.can_speak()
                });
                if let Some(chat) = chat
                    && !self.cooling_down(&caller, definition, now)
                {
                    let content = match &argument {
                        Some(argument) => format!("/{name} {argument}"),
                        None => format!("/{name}"),
                    };
                    let message = DiscordMessage {
                        id: interaction.id,
                        channel,
                        user,
                        author,
                        content,
                        reply_to: None,
                        sticker: false,
                        attachments: Vec::new(),
                        names: MentionNames::default(),
                    };
                    let rendered = in_game::render(
                        chat,
                        &message,
                        self.settings.link_encoder,
                        &self.settings.blocked_words,
                    );
                    self.send_queue
                        .extend(rendered.lines.into_iter().map(|text| Outgoing {
                            text,
                            origin: None,
                            last_part: true,
                        }));
                }
                self.run_command(
                    definition,
                    arguments,
                    caller,
                    Requester::Slash(interaction, chat),
                    now,
                )
            }
            Event::Connected(side) => self.set_connection(side, true, now),
            Event::Disconnected(side) => self.set_connection(side, false, now),
            Event::BridgeAccount(name) => {
                self.bridge_account = Some(name);
                vec![]
            }
            Event::Tick => vec![],
            Event::ButtonPress(press) => self.button_pressed(press, now),
            Event::ModalSubmit(submit) => self.modal_submitted(submit, now),
            Event::Fetched(fetched) => {
                let outcomes = self.lookups.fetched(fetched, now);
                self.lookup_outcomes(outcomes, now)
            }
            Event::Problem(problem) => vec![Action::Alert(alert(problem, RED))],
            Event::LoginPrompt(link) => {
                let mut actions = vec![Action::Alert(login_prompt(&link))];
                if let Some(token) = self.logout_reply.take() {
                    let text = format!("Open {link} and log in with the bridge account.");
                    actions.push(Action::EditResponse {
                        token,
                        embed: commands::result_embed(commands::LOGOUT.title, &text, YELLOW),
                    });
                }
                actions
            }
            Event::ShuttingDown => {
                let mut actions =
                    vec![Action::Alert(alert("Hybridge is stopping.".into(), YELLOW))];
                actions.extend(self.batches.drain(..).map(Batch::post));
                // Queued messages never reach the game, so their senders learn it.
                let mut unsent: Vec<MessageRef> = Vec::new();
                for origin in self.send_queue.drain(..).filter_map(|out| out.origin) {
                    if !unsent.contains(&origin) {
                        unsent.push(origin);
                    }
                }
                for origin in unsent {
                    actions.push(origin.react(REJECTED));
                    if self.waiting.remove(&origin) {
                        actions.push(origin.unreact(WAITING));
                    }
                }
                if self.minecraft_up && self.discord_up {
                    actions.extend(self.notice(OFFLINE, RED));
                }
                actions
            }
            Event::DiscordMessage(message) => {
                match self.chat_of(message.channel) {
                    Some(chat) if !message.author.bot => {
                        let origin = MessageRef {
                            channel: message.channel,
                            message: message.id,
                        };
                        // A mute in guild chat holds for the player's Discord account too.
                        if let Some((name, left)) = self.muted_for(message.user, now) {
                            let notice =
                                Self::muted_notice(&name, &message.author.display_name, left);
                            let mut actions = vec![origin.react(REJECTED)];
                            actions.push(origin.reply(notice, Vec::new()));
                            return actions;
                        }
                        let rendered = in_game::render(
                            chat,
                            &message,
                            self.settings.link_encoder,
                            &self.settings.blocked_words,
                        );
                        let count = rendered.lines.len();
                        self.send_queue
                            .extend(rendered.lines.into_iter().enumerate().map(|(i, text)| {
                                Outgoing {
                                    text,
                                    origin: Some(origin),
                                    last_part: i + 1 == count,
                                }
                            }));
                        self.just_queued = Some(origin);
                        let mut actions = Vec::new();
                        if rendered.censored {
                            let pick = message.id.get() % CENSORED.len() as u64;
                            actions.push(origin.react(CENSORED[pick as usize]));
                        }
                        if rendered.cut {
                            actions.push(origin.react(CUT));
                        }
                        // The command runs after the relayed message, as if it came from the game.
                        let command = self.prefix_command(&message.content);
                        // Only a line from the game proves who owns the account, so a link
                        // attempt on Discord gets a hint instead.
                        if let Some((definition, _)) = &command
                            && definition.command == Command::Link
                        {
                            let (hint, buttons) = self.link_hint(message.user);
                            actions.push(origin.reply(hint, buttons));
                        } else if let Some((definition, argument)) = command
                            && self.can_speak()
                        {
                            actions.extend(self.run_command(
                                definition,
                                argument.into_iter().collect(),
                                Caller::Discord(message.user),
                                Requester::Game(chat),
                                now,
                            ));
                        }
                        actions
                    }
                    _ => vec![],
                }
            }
        }
    }

    fn chat_line(
        &mut self,
        line: String,
        colors: &[(usize, u32)],
        officer: Option<String>,
        now: Instant,
    ) -> Vec<Action> {
        match chat_line::parse(&line) {
            Some(ChatLine::Message { name, .. }) if self.bridge_account.as_ref() == Some(&name) => {
                self.in_flight = None;
                self.set_account_state(AccountState::Speaking, "", now)
            }
            // Hypixel answers a send at once, so a rejection belongs to the last send.
            Some(ChatLine::Rejected(rejection)) => {
                let mut actions = self.reject_in_flight();
                let answered_online_line = std::mem::take(&mut self.online_line_in_flight);
                let state = match rejection {
                    Rejection::Repeat if answered_online_line => Some(AccountState::Speaking),
                    Rejection::Repeat | Rejection::Message => None,
                    Rejection::Muted => Some(AccountState::Muted),
                    Rejection::OutsideGuild => Some(AccountState::OutsideGuild),
                    Rejection::GuildChatOff => None,
                };
                if let Some(state) = state {
                    actions.extend(self.set_account_state(state, &line, now));
                }
                // The bridge reads and writes guild chat, so it turns guild chat on again, and
                // the online line after it shows whether it can speak.
                if rejection == Rejection::GuildChatOff {
                    for text in ["g toggle", ONLINE_LINE] {
                        self.send_queue.push_back(Outgoing {
                            text: text.into(),
                            origin: None,
                            last_part: true,
                        });
                    }
                    actions.push(Action::Alert(alert(
                        "Guild chat was turned off for the bridge account, so Hybridge turned it on again.".into(),
                        YELLOW,
                    )));
                }
                actions
            }
            Some(ChatLine::JoinRequest { player }) => self.join_request(&player),
            Some(ChatLine::Invitation { inviter, guild }) => self.invited(&inviter, &guild),
            Some(ChatLine::GuildActivity { text, player, good }) => {
                // The member list follows guild activity, also without activity notices.
                let mut actions = Vec::new();
                if let Some(player) = player.as_deref() {
                    actions.extend(self.roster_activity(&text, player));
                    actions.extend(self.mute_activity(&text, player, now));
                }
                let Some(channel) = self.settings.activity_channel else {
                    return actions;
                };
                let (text, player) = match officer {
                    Some(officer) => {
                        let text =
                            moderation::credit(&text, self.bridge_account.as_deref(), &officer);
                        // The notice names the officer, so the bridge account's head would mislead.
                        let player = player.filter(|player| {
                            self.bridge_account.as_deref() != Some(player.as_str())
                        });
                        (text, player)
                    }
                    None => (text, player),
                };
                actions.extend(self.post_now(
                    channel,
                    activity_embed(&text, player.as_deref(), if good { GREEN } else { RED }),
                ));
                actions
            }
            Some(ChatLine::List(list_line)) => self.collect_online(list_line, now),
            Some(ChatLine::Message {
                chat,
                rank,
                name,
                message,
            }) => {
                let command = self.prefix_command(&message);
                let mut actions = self.relay_line(chat, rank, &name, message, colors, now);
                // A muted account cannot answer, and Discord must not show a reply the game never saw.
                if let Some((definition, argument)) = command
                    && self.can_speak()
                {
                    actions.extend(self.run_command(
                        definition,
                        argument.into_iter().collect(),
                        Caller::Game(name),
                        Requester::Game(chat),
                        now,
                    ));
                }
                actions
            }
            None => vec![],
        }
    }

    // Discord's Administrator permission counts for nothing; only the configured roles do.
    fn level_of(&self, roles: &[NonZeroU64]) -> Level {
        if roles
            .iter()
            .any(|role| self.settings.operator_roles.contains(role))
        {
            Level::Operator
        } else if roles
            .iter()
            .any(|role| self.settings.officer_roles.contains(role))
        {
            Level::Officer
        } else {
            Level::Everyone
        }
    }

    fn relay_line(
        &mut self,
        chat: Chat,
        rank: Option<(String, usize)>,
        name: &str,
        message: String,
        colors: &[(usize, u32)],
        now: Instant,
    ) -> Vec<Action> {
        let Some(channel) = self.bridge_channel(chat) else {
            return vec![];
        };
        let rank = rank.as_ref().map(|(rank, offset)| {
            let color = colors
                .iter()
                .rev()
                .find(|&&(start, _)| start <= *offset)
                .map(|&(_, color)| color);
            (rank.as_str(), color)
        });
        self.add_to_batch(channel, chat_embed(rank, name, message), now)
    }

    fn run_command(
        &mut self,
        definition: &'static commands::Definition,
        arguments: Vec<String>,
        caller: Caller,
        requester: Requester,
        now: Instant,
    ) -> Vec<Action> {
        let argument = arguments.first().cloned();
        if self.cooling_down(&caller, definition, now) {
            // A refused game command gets no reply, so it cannot flood guild chat.
            return match requester {
                Requester::Game(_) => vec![],
                Requester::Slash(interaction, _) => vec![Action::Respond {
                    interaction,
                    response: Response::Embed {
                        embed: commands::failure_embed(
                            definition.title,
                            &format!(
                                "Wait a few seconds before you use /{} again.",
                                definition.name
                            ),
                        ),
                        ephemeral: true,
                    },
                }],
            };
        }
        self.cooldowns
            .retain(|(_, command), last| now.duration_since(*last) < commands::cooldown(*command));
        self.cooldowns
            .insert((caller.clone(), definition.command), now);
        match definition.command {
            Command::Status => {
                let (minecraft, discord) = (self.minecraft_up, self.discord_up);
                let uptime = now.duration_since(self.started.unwrap_or(now));
                let line = commands::status_line(minecraft, discord, uptime);
                match requester {
                    Requester::Game(chat) => self.reply_in_game(chat, line, now),
                    Requester::Slash(interaction, chat) => {
                        self.answer_in_game(chat, line);
                        vec![Action::Respond {
                            interaction,
                            response: Response::Embed {
                                embed: commands::status_embed(
                                    minecraft,
                                    discord,
                                    uptime,
                                    // A message in parts counts once.
                                    self.send_queue
                                        .iter()
                                        .filter(|out| out.origin.is_some() && out.last_part)
                                        .count(),
                                ),
                                ephemeral: false,
                            },
                        }]
                    }
                }
            }
            // Operator commands exist only on Discord, so the requester is a slash command.
            Command::Settings | Command::Reconnect => {
                let Requester::Slash(interaction, _) = requester else {
                    return vec![];
                };
                let mut actions = vec![Action::Respond {
                    interaction,
                    response: Response::Embed {
                        embed: if definition.command == Command::Settings {
                            commands::settings_embed(&self.settings.settings_rows)
                        } else {
                            commands::reconnect_embed(self.minecraft_up)
                        },
                        // Settings can show private values, and a reconnect concerns everyone.
                        ephemeral: definition.command == Command::Settings,
                    },
                }];
                if definition.command == Command::Reconnect && self.minecraft_up {
                    self.reconnecting = true;
                    actions.push(Action::ReconnectMinecraft);
                }
                actions
            }
            Command::Level => self.start_level(argument, caller, requester, now),
            // Moderation commands start from the slash command, which names the officer.
            Command::Mute
            | Command::Unmute
            | Command::Invite
            | Command::Kick
            | Command::Promote
            | Command::Demote
            | Command::SetRank
            | Command::Accept
            | Command::Leave
            | Command::Join
            | Command::MotdAdd
            | Command::MotdSet
            | Command::MotdClear
            | Command::Slow
            | Command::Logout
            | Command::Unlink => vec![],
            // From the game, !link redeems a code for the account of whoever wrote it.
            Command::Link => match (requester, caller) {
                (Requester::Game(chat), Caller::Game(player)) => {
                    let code = argument.unwrap_or_default();
                    self.redeem_link_code(&player, &code, chat, now)
                }
                _ => vec![],
            },
            Command::GuildInfo
            | Command::Quest
            | Command::Top
            | Command::Member
            | Command::History
            | Command::Log
            | Command::MotdPreview
            | Command::MotdList => match requester {
                Requester::Slash(interaction, _) => {
                    self.start_query(definition, argument, interaction)
                }
                // Queries are slash commands only, because their output spans many lines.
                Requester::Game(_) => vec![],
            },
            Command::Online if !self.minecraft_up => self.fail_online(
                requester,
                "The bridge is not connected to Hypixel.",
                false,
                now,
            ),
            Command::Online => {
                let mut actions = Vec::new();
                if let Requester::Slash(interaction, _) = &requester {
                    actions.push(Action::Respond {
                        interaction: interaction.clone(),
                        response: Response::Deferred { ephemeral: false },
                    });
                }
                let request = self.online_request.get_or_insert_with(|| {
                    self.send_queue.push_back(Outgoing {
                        text: ONLINE_QUERY.into(),
                        origin: None,
                        last_part: true,
                    });
                    OnlineRequest {
                        deadline: None,
                        requesters: Vec::new(),
                        list: OnlineList::default(),
                    }
                });
                request
                    .requesters
                    .push((requester, online::OnlineOptions::from_arguments(&arguments)));
                actions
            }
        }
    }

    fn collect_online(&mut self, list_line: ListLine, now: Instant) -> Vec<Action> {
        if let ListLine::Name(name) = list_line {
            self.guild_name = Some(name);
            return vec![];
        }
        let Some(request) = &mut self.online_request else {
            return vec![];
        };
        let list = &mut request.list;
        match list_line {
            // Kept above, whether or not a list was asked for.
            ListLine::Name(_) => {}
            ListLine::Rank(rank) => list.groups.push((rank, Vec::new())),
            ListLine::Members(members) => {
                if let Some((_, group)) = list.groups.last_mut() {
                    group.extend(members);
                }
            }
            ListLine::Total(total) => list.total = total,
            ListLine::Online(online) => list.online = online,
            ListLine::End => {
                let request = self
                    .online_request
                    .take()
                    .expect("the request is still pending");
                let mut actions = Vec::new();
                for (requester, options) in request.requesters {
                    actions.extend(match requester {
                        Requester::Game(chat) => {
                            let line = online::online_line(
                                &request.list,
                                &options,
                                in_game::line_room(chat),
                            );
                            self.reply_in_game(chat, line, now)
                        }
                        Requester::Slash(interaction, chat) => {
                            if let Some(chat) = chat {
                                let line = online::online_line(
                                    &request.list,
                                    &options,
                                    in_game::line_room(chat),
                                );
                                self.answer_in_game(Some(chat), line);
                            }
                            let links = &self.links;
                            let mut embeds =
                                online::online_embeds(&request.list, &options, |name| {
                                    links.of_player(name).map(|link| link.discord)
                                })
                                .into_iter();
                            let first = embeds.next().expect("one embed at least");
                            std::iter::once(Action::EditResponse {
                                token: interaction.token.clone(),
                                embed: first,
                            })
                            .chain(embeds.map(|embed| Action::FollowUp {
                                token: interaction.token.clone(),
                                embed,
                            }))
                            .collect()
                        }
                    });
                }
                return actions;
            }
        }
        vec![]
    }

    // A deferred slash command already has its first response, so the answer edits it.
    fn fail_online(
        &mut self,
        requester: Requester,
        text: &str,
        deferred: bool,
        now: Instant,
    ) -> Vec<Action> {
        let embed = commands::failure_embed(commands::ONLINE.title, text);
        if let Requester::Slash(_, chat) = &requester {
            self.answer_in_game(*chat, text.into());
        }
        match requester {
            Requester::Game(chat) => self.reply_in_game(chat, text.into(), now),
            Requester::Slash(interaction, _) if deferred => vec![Action::EditResponse {
                token: interaction.token,
                embed,
            }],
            Requester::Slash(interaction, _) => vec![Action::Respond {
                interaction,
                response: Response::Embed {
                    embed,
                    ephemeral: false,
                },
            }],
        }
    }

    // The slash reply already shows the answer on Discord, so it goes to the game only.
    fn answer_in_game(&mut self, chat: Option<Chat>, text: String) {
        if let Some(chat) = chat {
            let (text, _) = in_game::censor(&text, &self.settings.blocked_words);
            let text = in_game::hypixel_safe(&text);
            self.send_queue.push_back(Outgoing {
                text: in_game::fit_line(chat.chat_prefix(), &text),
                origin: None,
                last_part: true,
            });
        }
    }

    // The echo of the reply never reaches Discord, so the core posts it there itself.
    // A reply can repeat a member's words, so it passes the blocked words too.
    fn reply_in_game(&mut self, chat: Chat, text: String, now: Instant) -> Vec<Action> {
        let (text, _) = in_game::censor(&text, &self.settings.blocked_words);
        let line = in_game::fit_line(chat.chat_prefix(), &in_game::hypixel_safe(&text));
        // The bridge channel shows the answer as the game got it.
        let text = line[chat.chat_prefix().len() + 1..].to_string();
        self.send_queue.push_back(Outgoing {
            text: line,
            origin: None,
            last_part: true,
        });
        let Some(channel) = self.bridge_channel(chat) else {
            return vec![];
        };
        let account = self.bridge_account.clone().unwrap_or_default();
        self.add_to_batch(channel, chat_embed(None, &account, text), now)
    }

    fn add_to_batch(&mut self, channel: NonZeroU64, embed: Embed, now: Instant) -> Vec<Action> {
        let index = match self
            .batches
            .iter()
            .position(|batch| batch.channel == channel)
        {
            Some(index) => index,
            None => {
                self.batches.push(Batch::new(channel, now));
                self.batches.len() - 1
            }
        };
        let Err(embed) = self.batches[index].add(embed) else {
            return vec![];
        };
        let mut fresh = Batch::new(channel, now);
        let _ = fresh.add(embed);
        vec![std::mem::replace(&mut self.batches[index], fresh).post()]
    }

    fn prefix_command(
        &self,
        text: &str,
    ) -> Option<(&'static commands::Definition, Option<String>)> {
        let mut words = text
            .strip_prefix(self.settings.command_prefix.as_str())?
            .split(' ');
        let definition = commands::find(words.next()?).filter(|definition| {
            definition.level == Level::Everyone && definition.kind == commands::Kind::Member
        })?;
        let argument = words.find(|word| !word.is_empty()).map(String::from);
        Some((definition, argument))
    }

    fn chat_of(&self, channel: NonZeroU64) -> Option<Chat> {
        [Chat::Guild, Chat::Officer]
            .into_iter()
            .find(|&chat| self.bridge_channel(chat) == Some(channel))
    }

    fn can_speak(&self) -> bool {
        !matches!(
            self.account_state,
            Some(AccountState::Muted | AccountState::OutsideGuild)
        )
    }

    fn cooling_down(
        &self,
        caller: &Caller,
        definition: &commands::Definition,
        now: Instant,
    ) -> bool {
        self.cooldowns
            .get(&(caller.clone(), definition.command))
            .is_some_and(|last| now.duration_since(*last) < definition.cooldown)
    }

    fn bridge_channel(&self, chat: Chat) -> Option<NonZeroU64> {
        match chat {
            Chat::Guild => self.settings.guild_channel,
            Chat::Officer => self.settings.officer_channel,
        }
    }

    fn send_next(&mut self, now: Instant) -> Vec<Action> {
        let waited = self
            .last_send
            .is_none_or(|last| now.duration_since(last) >= SEND_INTERVAL);
        if !self.minecraft_up || !waited {
            return vec![];
        }
        let Some(out) = self.send_queue.pop_front() else {
            return vec![];
        };
        self.last_send = Some(now);
        self.in_flight = out.origin;
        self.online_line_in_flight = out.text == ONLINE_LINE;
        self.moderation_sent(&out.text, now);
        self.query_sent(&out.text, now);
        if out.text == ONLINE_QUERY
            && let Some(request) = &mut self.online_request
        {
            request.deadline = Some(now + ONLINE_TIMEOUT);
        }
        let mut actions = vec![Action::SendInGame(out.text)];
        if let Some(origin) = out.origin
            && out.last_part
            && self.waiting.remove(&origin)
        {
            actions.push(origin.unreact(WAITING));
        }
        actions
    }

    fn reject_in_flight(&mut self) -> Vec<Action> {
        let Some(origin) = self.in_flight.take() else {
            return vec![];
        };
        self.send_queue.retain(|out| out.origin != Some(origin));
        let mut actions = vec![origin.react(REJECTED)];
        if self.waiting.remove(&origin) {
            actions.push(origin.unreact(WAITING));
        }
        actions
    }

    fn set_account_state(&mut self, state: AccountState, reply: &str, now: Instant) -> Vec<Action> {
        self.next_speak_check =
            (state != AccountState::Speaking).then(|| now + SPEAK_CHECK_INTERVAL);
        let before = self.account_state.replace(state);
        if before == Some(state) {
            return vec![];
        }
        // The first known state only sets the gauges; nothing changed for operators.
        if before.is_none() && state == AccountState::Speaking {
            return vec![Action::SetAccountState(state)];
        }
        let alert = match state {
            AccountState::Speaking => alert("The bridge account can speak again.".into(), GREEN),
            AccountState::Muted => alert(
                format!(
                    "The bridge account is muted, so Discord messages do not reach the game. Hypixel says: {reply}"
                ),
                RED,
            ),
            AccountState::OutsideGuild => alert(
                format!(
                    "The bridge account is not in a guild, so Discord messages do not reach the game. Invite {} to your guild in the game, or run /join <guild>. Hypixel says: {reply}",
                    self.bridge_account
                        .as_deref()
                        .unwrap_or("the bridge account")
                ),
                RED,
            ),
        };
        vec![Action::Alert(alert), Action::SetAccountState(state)]
    }

    fn notice(&mut self, text: &str, color: u32) -> Vec<Action> {
        self.announced_online = text == ONLINE;
        match self.settings.guild_channel {
            Some(channel) => self.post_now(channel, notice(text, color)),
            None => vec![],
        }
    }

    // Lines that wait for their post go out first, so the new post keeps its place.
    fn post_now(&mut self, channel: NonZeroU64, embed: Embed) -> Vec<Action> {
        let mut actions: Vec<Action> = self
            .batches
            .extract_if(.., |batch| batch.channel == channel)
            .map(Batch::post)
            .collect();
        actions.push(Action::PostEmbeds {
            channel,
            embeds: vec![embed],
        });
        actions
    }

    fn set_connection(&mut self, side: Side, up: bool, now: Instant) -> Vec<Action> {
        let was_ready = self.minecraft_up && self.discord_up;
        let was_up = match side {
            Side::Minecraft => self.minecraft_up,
            Side::Discord => self.discord_up,
        };
        if was_up == up {
            return vec![];
        }
        if side == Side::Minecraft && up {
            // Ranks and members can change while the bridge is away.
            self.roster_on_login();
            // Limbo has no lobby chat, so the chat lines are mostly guild chat.
            self.send_queue.push_front(Outgoing {
                text: "limbo".into(),
                origin: None,
                last_part: true,
            });
            self.send_queue.insert(
                1,
                Outgoing {
                    text: ONLINE_LINE.into(),
                    origin: None,
                    last_part: true,
                },
            );
        }
        match side {
            Side::Minecraft => self.minecraft_up = up,
            Side::Discord => self.discord_up = up,
        }
        let name = match side {
            Side::Minecraft => "Hypixel",
            Side::Discord => "Discord",
        };
        let planned = side == Side::Minecraft && !up && std::mem::take(&mut self.reconnecting);
        if side == Side::Minecraft {
            self.reconnect_deadline = planned.then(|| now + RECONNECT_GRACE);
        }
        let quiet = match (side, up) {
            (Side::Discord, false) => {
                self.discord_down_since = Some(now);
                true
            }
            (Side::Discord, true) => {
                self.discord_down_since.take().is_some()
                    && !std::mem::take(&mut self.discord_down_alerted)
            }
            (Side::Minecraft, _) => false,
        };
        let mut actions = Vec::new();
        if !quiet {
            actions.push(Action::Alert(if up {
                alert(format!("Connected to {name}."), GREEN)
            } else if planned && self.logout_reply.is_some() {
                alert(
                    "Logging out of Hypixel, as requested with /logout.".into(),
                    YELLOW,
                )
            } else if planned {
                alert(
                    "Reconnecting to Hypixel, as requested with /reconnect.".into(),
                    YELLOW,
                )
            } else {
                alert(format!("Disconnected from {name}."), RED)
            }));
        }
        let ready = self.minecraft_up && self.discord_up;
        if ready == was_ready {
            return actions;
        }
        actions.push(Action::SetReadiness(ready));
        // Without Discord, the notice cannot reach the bridge channel. Members never saw a quick
        // Discord resume, so it gets no notice when their last notice said online.
        let unseen = side == Side::Discord && quiet && self.announced_online;
        if self.discord_up && !unseen {
            actions.extend(if ready {
                self.notice(ONLINE, GREEN)
            } else if planned {
                self.notice(RECONNECTING, YELLOW)
            } else {
                self.notice(OFFLINE, RED)
            });
        }
        actions
    }
}

#[cfg(test)]
mod tests;
