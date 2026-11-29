mod chat_line;
mod commands;
mod embeds;
mod in_game;
mod links;

use std::collections::{HashMap, HashSet, VecDeque};
use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use chat_line::{Chat, ChatLine, ListLine, Rejection};
pub use commands::DEFINITIONS as COMMANDS;
use commands::{Command, Level, OnlineList};
pub use embeds::Embed;
use embeds::{
    BATCH_WINDOW, Batch, GREEN, RED, YELLOW, activity_embed, alert, chat_embed, login_prompt,
    notice,
};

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
    pub user: NonZeroU64,
    pub roles: Vec<NonZeroU64>,
}

#[derive(Debug, PartialEq)]
pub enum Response {
    // Discord shows "thinking" until EditResponse replaces it.
    Deferred,
    Embed { embed: Embed, ephemeral: bool },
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
    SetAccountState(AccountState),
    Respond {
        interaction: Interaction,
        response: Response,
    },
    EditResponse {
        token: String,
        embed: Embed,
    },
    // An ephemeral message after the first response to a slash command.
    FollowUp {
        token: String,
        embed: Embed,
    },
    ReconnectMinecraft,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Caller {
    Game(String),
    Discord(NonZeroU64),
}

enum Requester {
    Game(Chat),
    Slash(Interaction),
}

// Hypixel answers /g online at once, so a longer wait means no answer.
const ONLINE_TIMEOUT: Duration = Duration::from_secs(10);
const ONLINE_QUERY: &str = "g online";
// Hypixel's answer to this line shows at once whether the bridge account can speak.
const ONLINE_LINE: &str = "gc The bridge is online.";

struct OnlineRequest {
    // Set once the query goes out, so time in the send queue does not count.
    deadline: Option<Instant>,
    requesters: Vec<Requester>,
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

const WAITING: &str = "⏳";
const REJECTED: &str = "❌";
// Playful feedback that part of a message was censored. The message ID picks one,
// so the core stays deterministic.
const CENSORED: [&str; 9] = ["🫢", "🤐", "😳", "🧼", "👀", "🚨", "🤬", "🙅", "🪤"];

struct Outgoing {
    text: String,
    origin: Option<MessageRef>,
    last_part: bool,
}

pub struct Settings {
    pub guild_channel: NonZeroU64,
    pub officer_channel: Option<NonZeroU64>,
    pub activity_channel: Option<NonZeroU64>,
    pub link_encoder: LinkEncoder,
    pub blocked_words: Vec<String>,
    pub command_prefix: String,
    pub officer_roles: Vec<NonZeroU64>,
    pub operator_roles: Vec<NonZeroU64>,
    pub settings_rows: Vec<(String, String, String)>,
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
    started: Option<Instant>,
    // Set by /reconnect, so members see a planned reconnect instead of an outage.
    reconnecting: bool,
    // A planned reconnect that takes longer than this becomes an outage for members.
    reconnect_deadline: Option<Instant>,
    online_line_in_flight: bool,
    next_speak_check: Option<Instant>,
}

impl Core {
    pub fn new(settings: Settings) -> Self {
        Self {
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
            started: None,
            reconnecting: false,
            reconnect_deadline: None,
            online_line_in_flight: false,
            next_speak_check: None,
        }
    }

    pub fn handle(&mut self, event: Event, now: Instant) -> Vec<Action> {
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
        if let Some(request) = self
            .online_request
            .take_if(|request| request.deadline.is_some_and(|deadline| now >= deadline))
        {
            for requester in request.requesters {
                actions.extend(self.fail_online(requester, "Hypixel did not answer.", true, now));
            }
        }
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
            Event::ChatLine(ChatText { text: line, colors }) => match chat_line::parse(&line) {
                Some(ChatLine::Message { name, .. })
                    if self.bridge_account.as_ref() == Some(&name) =>
                {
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
                    };
                    if let Some(state) = state {
                        actions.extend(self.set_account_state(state, &line, now));
                    }
                    actions
                }
                Some(ChatLine::GuildActivity { text, player, good }) => {
                    let Some(channel) = self.settings.activity_channel else {
                        return vec![];
                    };
                    self.post_now(
                        channel,
                        activity_embed(&text, &player, if good { GREEN } else { RED }),
                    )
                }
                Some(ChatLine::List(list_line)) => self.collect_online(list_line, now),
                Some(ChatLine::Message {
                    chat,
                    rank,
                    name,
                    message,
                }) => {
                    let command = message
                        .strip_prefix(self.settings.command_prefix.as_str())
                        .and_then(|rest| rest.split(' ').next())
                        .and_then(commands::find)
                        .filter(|definition| definition.level == Level::Everyone);
                    let mut actions = self.relay_line(chat, rank, &name, message, &colors, now);
                    // A muted account cannot answer, and Discord must not show a reply the game never saw.
                    if let Some(definition) = command
                        && !matches!(
                            self.account_state,
                            Some(AccountState::Muted | AccountState::OutsideGuild)
                        )
                    {
                        actions.extend(self.run_command(
                            definition,
                            Caller::Game(name),
                            Requester::Game(chat),
                            Level::Everyone,
                            now,
                        ));
                    }
                    actions
                }
                None => vec![],
            },
            Event::SlashCommand(SlashCommand {
                interaction,
                name,
                user,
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
                    return refusal(
                        "Not allowed",
                        format!("Only {} can use /{name}.", definition.level.members()),
                    );
                }
                self.run_command(
                    definition,
                    Caller::Discord(user),
                    Requester::Slash(interaction),
                    level,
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
            Event::Problem(problem) => vec![Action::Alert(alert(problem, RED))],
            Event::LoginPrompt(link) => vec![Action::Alert(login_prompt(&link))],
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
                let chat = [Chat::Guild, Chat::Officer]
                    .into_iter()
                    .find(|&chat| self.relay_channel(chat) == Some(message.channel));
                match chat {
                    Some(chat) if !message.author.bot => {
                        let origin = MessageRef {
                            channel: message.channel,
                            message: message.id,
                        };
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
                        if rendered.censored {
                            let pick = message.id.get() % CENSORED.len() as u64;
                            return vec![origin.react(CENSORED[pick as usize])];
                        }
                    }
                    _ => {}
                }
                vec![]
            }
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
        let Some(channel) = self.relay_channel(chat) else {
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
        definition: &commands::Definition,
        caller: Caller,
        requester: Requester,
        level: Level,
        now: Instant,
    ) -> Vec<Action> {
        let key = (caller, definition.command);
        if self
            .cooldowns
            .get(&key)
            .is_some_and(|last| now.duration_since(*last) < definition.cooldown)
        {
            // A refused game command gets no reply, so it cannot flood guild chat.
            return match requester {
                Requester::Game(_) => vec![],
                Requester::Slash(interaction) => vec![Action::Respond {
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
        self.cooldowns.insert(key, now);
        match definition.command {
            Command::Status => {
                let (minecraft, discord) = (self.minecraft_up, self.discord_up);
                match requester {
                    Requester::Game(chat) => {
                        self.reply_in_game(chat, commands::status_line(minecraft, discord), now)
                    }
                    Requester::Slash(interaction) => {
                        let mut actions = vec![Action::Respond {
                            interaction: interaction.clone(),
                            response: Response::Embed {
                                embed: commands::status_embed(minecraft, discord),
                                ephemeral: false,
                            },
                        }];
                        if level == Level::Operator {
                            let uptime = now.duration_since(self.started.unwrap_or(now));
                            actions.push(Action::FollowUp {
                                token: interaction.token,
                                embed: commands::operator_status_embed(
                                    uptime,
                                    self.send_queue.len(),
                                ),
                            });
                        }
                        actions
                    }
                }
            }
            // Operator commands exist only on Discord, so the requester is a slash command.
            Command::Settings | Command::Reconnect => {
                let Requester::Slash(interaction) = requester else {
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
                        ephemeral: true,
                    },
                }];
                if definition.command == Command::Reconnect && self.minecraft_up {
                    self.reconnecting = true;
                    actions.push(Action::ReconnectMinecraft);
                }
                actions
            }
            Command::Online if !self.minecraft_up => self.fail_online(
                requester,
                "The bridge is not connected to Hypixel.",
                false,
                now,
            ),
            Command::Online => {
                let mut actions = Vec::new();
                if let Requester::Slash(interaction) = &requester {
                    actions.push(Action::Respond {
                        interaction: interaction.clone(),
                        response: Response::Deferred,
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
                request.requesters.push(requester);
                actions
            }
        }
    }

    fn collect_online(&mut self, list_line: ListLine, now: Instant) -> Vec<Action> {
        let Some(request) = &mut self.online_request else {
            return vec![];
        };
        let list = &mut request.list;
        match list_line {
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
                for requester in request.requesters {
                    actions.extend(match requester {
                        Requester::Game(chat) => {
                            let line =
                                commands::online_line(&request.list, in_game::line_room(chat));
                            self.reply_in_game(chat, line, now)
                        }
                        Requester::Slash(interaction) => vec![Action::EditResponse {
                            token: interaction.token,
                            embed: commands::online_embed(&request.list),
                        }],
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
        match requester {
            Requester::Game(chat) => self.reply_in_game(chat, text.into(), now),
            Requester::Slash(interaction) if deferred => vec![Action::EditResponse {
                token: interaction.token,
                embed,
            }],
            Requester::Slash(interaction) => vec![Action::Respond {
                interaction,
                response: Response::Embed {
                    embed,
                    ephemeral: false,
                },
            }],
        }
    }

    // The echo of the reply never reaches Discord, so the core posts it there itself.
    fn reply_in_game(&mut self, chat: Chat, text: String, now: Instant) -> Vec<Action> {
        self.send_queue.push_back(Outgoing {
            text: format!("{} {text}", chat.chat_prefix()),
            origin: None,
            last_part: true,
        });
        let Some(channel) = self.relay_channel(chat) else {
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

    fn relay_channel(&self, chat: Chat) -> Option<NonZeroU64> {
        match chat {
            Chat::Guild => Some(self.settings.guild_channel),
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
                    "The bridge account is not in a guild, so Discord messages do not reach the game. Hypixel says: {reply}"
                ),
                RED,
            ),
        };
        vec![Action::Alert(alert), Action::SetAccountState(state)]
    }

    fn notice(&mut self, text: &str, color: u32) -> Vec<Action> {
        self.post_now(self.settings.guild_channel, notice(text, color))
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
        let mut actions = vec![Action::Alert(if up {
            alert(format!("Connected to {name}."), GREEN)
        } else if planned {
            alert(
                "Reconnecting to Hypixel, as requested with /reconnect.".into(),
                YELLOW,
            )
        } else {
            alert(format!("Disconnected from {name}."), RED)
        })];
        let ready = self.minecraft_up && self.discord_up;
        if ready == was_ready {
            return actions;
        }
        actions.push(Action::SetReadiness(ready));
        // Without Discord, the notice cannot reach the relay channel.
        if self.discord_up {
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
mod tests {
    use super::*;

    const GUILD_CHANNEL: NonZeroU64 = NonZeroU64::new(42).unwrap();
    const OFFICER_CHANNEL: NonZeroU64 = NonZeroU64::new(43).unwrap();
    const MESSAGE_ID: NonZeroU64 = NonZeroU64::new(1000).unwrap();

    fn settings() -> Settings {
        Settings {
            guild_channel: GUILD_CHANNEL,
            officer_channel: Some(OFFICER_CHANNEL),
            activity_channel: Some(GUILD_CHANNEL),
            link_encoder: LinkEncoder::Pridge,
            blocked_words: Vec::new(),
            command_prefix: "!".into(),
            officer_roles: vec![NonZeroU64::new(OFFICER_ROLE).unwrap()],
            operator_roles: vec![NonZeroU64::new(OPERATOR_ROLE).unwrap()],
            settings_rows: vec![
                (
                    "discord.token".into(),
                    "[hidden]".into(),
                    "HYBRIDGE__DISCORD__TOKEN".into(),
                ),
                ("metrics.port".into(), "9090".into(), "default".into()),
            ],
        }
    }

    const OFFICER_ROLE: u64 = 21;
    const OPERATOR_ROLE: u64 = 22;

    const GREEN: u32 = 0x57F287;
    const RED: u32 = 0xED4245;
    const YELLOW: u32 = 0xFEE75C;

    fn notice(text: &str, color: u32) -> Action {
        Action::PostEmbeds {
            channel: GUILD_CHANNEL,
            embeds: vec![Embed {
                author: Some(text.into()),
                icon_url: None,
                color,
                description: String::new(),
                fields: Vec::new(),
            }],
        }
    }

    fn alert(text: &str, color: u32) -> Action {
        Action::Alert(Embed {
            author: None,
            icon_url: None,
            color,
            description: text.into(),
            fields: Vec::new(),
        })
    }

    fn line(text: &str) -> Event {
        Event::ChatLine(ChatText {
            text: text.into(),
            colors: Vec::new(),
        })
    }

    const GRAY: u32 = 0xAAAAAA;

    fn embed(rank: Option<&str>, name: &str, color: u32, lines: &[&str]) -> Embed {
        Embed {
            author: Some(match rank {
                Some(rank) => format!("[{rank}] {name}"),
                None => name.into(),
            }),
            icon_url: Some(format!("https://mc-heads.net/avatar/{name}")),
            color,
            description: lines.join("\n"),
            fields: Vec::new(),
        }
    }

    fn embeds_to(channel: NonZeroU64, embeds: Vec<Embed>) -> Action {
        Action::PostEmbeds { channel, embeds }
    }

    // Lines wait up to a second for more lines, so the post comes with a tick.
    fn relay(core: &mut Core, event: Event) -> Vec<Action> {
        let now = Instant::now();
        let mut actions = core.handle(event, now);
        actions.extend(core.handle(Event::Tick, now + Duration::from_secs(1)));
        actions
    }

    #[test]
    fn chat_lines() {
        let steve = |rank, lines: &[&str]| embed(Some(rank), "Steve", GRAY, lines);
        let cases = [
            (
                "captured: own guild chat line",
                "Guild > [VIP+] KRISTIAAAAAAAAAN [GM]: hybridge test 1795900973: guild chat at 10:30",
                vec![embeds_to(
                    GUILD_CHANNEL,
                    vec![embed(
                        Some("VIP+"),
                        "KRISTIAAAAAAAAAN",
                        GRAY,
                        &["hybridge test 1795900973: guild chat at 10:30"],
                    )],
                )],
            ),
            (
                "captured: repeated message rejection",
                "You cannot say the same message twice!",
                vec![],
            ),
            (
                "captured: lobby join",
                "[MVP+] KnightBoxer joined the lobby!",
                vec![],
            ),
            ("captured: busy status", "You are currently BUSY", vec![]),
            (
                "captured: status reminder",
                "REMINDER: Your Online Status is currently set to Busy",
                vec![],
            ),
            (
                "rank and guild rank",
                "Guild > [MVP+] Steve [Officer]: hello there",
                vec![embeds_to(
                    GUILD_CHANNEL,
                    vec![steve("MVP+", &["hello there"])],
                )],
            ),
            (
                "no Hypixel rank",
                "Guild > Alex_99 [Member]: hi",
                vec![embeds_to(
                    GUILD_CHANNEL,
                    vec![embed(None, "Alex_99", GRAY, &["hi"])],
                )],
            ),
            (
                "no guild rank",
                "Guild > [VIP] Steve: hi",
                vec![embeds_to(GUILD_CHANNEL, vec![steve("VIP", &["hi"])])],
            ),
            (
                "colon in the message",
                "Guild > [MVP++] Steve [GM]: time: 10:30",
                vec![embeds_to(
                    GUILD_CHANNEL,
                    vec![steve("MVP++", &["time: 10:30"])],
                )],
            ),
            (
                "officer chat",
                "Officer > [VIP] Steve [Officer]: hi",
                vec![embeds_to(OFFICER_CHANNEL, vec![steve("VIP", &["hi"])])],
            ),
            ("party chat", "Party > [VIP] Steve: hi", vec![]),
            ("private message", "From [VIP] Steve: hi", vec![]),
            (
                "lobby line",
                "You are currently connected to server mini123A",
                vec![],
            ),
            ("empty message", "Guild > [VIP] Steve [Member]: ", vec![]),
        ];
        for (name, text, expected) in cases {
            let mut core = Core::new(settings());
            assert_eq!(relay(&mut core, line(text)), expected, "{name}");
        }
    }

    #[test]
    fn embed_color_is_the_rank_color() {
        let captured = |text: &str, colors: &[(usize, u32)]| {
            Event::ChatLine(ChatText {
                text: text.into(),
                colors: colors.to_vec(),
            })
        };
        let cases = [
            (
                "captured: guild chat",
                captured(
                    "Guild > [VIP+] KRISTIAAAAAAAAAN [GM]: kris: color test 0102",
                    &[
                        (0, 43520),
                        (8, 5635925),
                        (12, 16755200),
                        (13, 5635925),
                        (32, 11184810),
                        (36, 16777215),
                    ],
                ),
                GUILD_CHANNEL,
                "kris: color test 0102",
            ),
            (
                "captured: officer chat",
                captured(
                    "Officer > [VIP+] KRISTIAAAAAAAAAN [GM]: kris: officer color 0102",
                    &[
                        (0, 43690),
                        (10, 5635925),
                        (14, 16755200),
                        (15, 5635925),
                        (34, 11184810),
                        (38, 16777215),
                    ],
                ),
                OFFICER_CHANNEL,
                "kris: officer color 0102",
            ),
        ];
        for (name, event, channel, text) in cases {
            let mut core = Core::new(settings());
            assert_eq!(
                relay(&mut core, event),
                [embeds_to(
                    channel,
                    vec![embed(Some("VIP+"), "KRISTIAAAAAAAAAN", 0x55FF55, &[text])]
                )],
                "{name}"
            );
        }
    }

    #[test]
    fn each_post_holds_one_player() {
        let mut core = Core::new(settings());
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let steve = |lines: &[&str]| {
            embeds_to(
                GUILD_CHANNEL,
                vec![embed(Some("VIP"), "Steve", GRAY, lines)],
            )
        };
        let steps = [
            (line("Guild > [VIP] Steve: one"), 0, vec![]),
            (line("Guild > [VIP] Steve: two"), 300, vec![]),
            (
                line("Guild > Alex: three"),
                600,
                vec![steve(&["one", "two"])],
            ),
            (line("Officer > Alex: secret"), 700, vec![]),
            (Event::Tick, 1599, vec![]),
            (
                Event::Tick,
                1600,
                vec![embeds_to(
                    GUILD_CHANNEL,
                    vec![embed(None, "Alex", GRAY, &["three"])],
                )],
            ),
            (
                Event::Tick,
                1700,
                vec![embeds_to(
                    OFFICER_CHANNEL,
                    vec![embed(None, "Alex", GRAY, &["secret"])],
                )],
            ),
            (line("Guild > [VIP] Steve: four"), 1800, vec![]),
            (Event::Tick, 2800, vec![steve(&["four"])]),
        ];
        for (step, (event, ms, expected)) in steps.into_iter().enumerate() {
            assert_eq!(core.handle(event, at(ms)), expected, "step {step}");
        }
    }

    fn activity(text: &str, player: &str, color: u32) -> Embed {
        Embed {
            author: Some(text.into()),
            icon_url: Some(format!("https://mc-heads.net/avatar/{player}")),
            color,
            description: String::new(),
            fields: Vec::new(),
        }
    }

    #[test]
    fn guild_activity_becomes_compact_embeds() {
        let cases = [
            (
                "Guild > Steve joined.",
                activity("Steve joined.", "Steve", GREEN),
            ),
            ("Guild > Steve left.", activity("Steve left.", "Steve", RED)),
            (
                "[VIP] Steve joined the guild!",
                activity("[VIP] Steve joined the guild!", "Steve", GREEN),
            ),
            (
                "[MVP+] Alex left the guild!",
                activity("[MVP+] Alex left the guild!", "Alex", RED),
            ),
            (
                "[VIP] Steve was kicked from the guild by [MVP++] Boss!",
                activity(
                    "[VIP] Steve was kicked from the guild by [MVP++] Boss!",
                    "Steve",
                    RED,
                ),
            ),
            (
                "[VIP] Steve was promoted from Member to Officer",
                activity(
                    "[VIP] Steve was promoted from Member to Officer",
                    "Steve",
                    GREEN,
                ),
            ),
            (
                "[VIP] Steve was demoted from Officer to Member",
                activity(
                    "[VIP] Steve was demoted from Officer to Member",
                    "Steve",
                    RED,
                ),
            ),
            (
                "[MVP++] Boss has muted [VIP] Steve for 1h",
                activity("[MVP++] Boss has muted [VIP] Steve for 1h", "Steve", RED),
            ),
            (
                "[MVP++] Boss has unmuted [VIP] Steve",
                activity("[MVP++] Boss has unmuted [VIP] Steve", "Steve", GREEN),
            ),
            (
                "[MVP++] Boss has muted the guild chat for 30m",
                activity("[MVP++] Boss has muted the guild chat for 30m", "Boss", RED),
            ),
            (
                "[MVP++] Boss has unmuted the guild chat!",
                activity("[MVP++] Boss has unmuted the guild chat!", "Boss", GREEN),
            ),
        ];
        for (text, expected) in cases {
            let mut core = Core::new(settings());
            assert_eq!(
                core.handle(line(text), Instant::now()),
                [embeds_to(GUILD_CHANNEL, vec![expected])],
                "{text}"
            );
        }
    }

    #[test]
    fn guild_activity_follows_the_settings() {
        let activity_channel = NonZeroU64::new(77).unwrap();
        let mut core = Core::new(Settings {
            activity_channel: Some(activity_channel),
            ..settings()
        });
        assert_eq!(
            core.handle(line("Guild > Steve joined."), Instant::now()),
            [embeds_to(
                activity_channel,
                vec![activity("Steve joined.", "Steve", GREEN)]
            )]
        );
        let mut core = Core::new(Settings {
            activity_channel: None,
            ..settings()
        });
        assert_eq!(
            core.handle(line("Guild > Steve joined."), Instant::now()),
            []
        );
    }

    #[test]
    fn guild_activity_comes_after_waiting_lines() {
        let mut core = Core::new(settings());
        let now = Instant::now();
        core.handle(line("Guild > [VIP] Steve: bye all"), now);
        assert_eq!(
            core.handle(line("Guild > Steve left."), now),
            [
                embeds_to(
                    GUILD_CHANNEL,
                    vec![embed(Some("VIP"), "Steve", GRAY, &["bye all"])]
                ),
                embeds_to(GUILD_CHANNEL, vec![activity("Steve left.", "Steve", RED)]),
            ]
        );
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
            user: NonZeroU64::new(user).unwrap(),
            roles: roles
                .iter()
                .map(|&role| NonZeroU64::new(role).unwrap())
                .collect(),
        })
    }

    #[test]
    fn operator_commands_need_the_operator_role() {
        let cases = [
            ("no role", vec![]),
            ("officer", vec![OFFICER_ROLE]),
            ("unknown role", vec![99]),
        ];
        for (name, roles) in cases {
            for command in ["settings", "reconnect"] {
                let (mut core, now) = ready_core();
                assert_eq!(
                    core.handle(slash_with_roles(command, 7, "t1", &roles), now),
                    [reply(
                        "t1",
                        answer(
                            "Not allowed",
                            &format!("Only operators can use /{command}."),
                            RED
                        ),
                        true
                    )],
                    "{name}: {command}"
                );
            }
        }
    }

    #[test]
    fn settings_show_values_and_sources_to_operators() {
        let (mut core, now) = ready_core();
        assert_eq!(
            core.handle(
                slash_with_roles("settings", 7, "t1", &[OFFICER_ROLE, OPERATOR_ROLE]),
                now
            ),
            [reply(
                "t1",
                Embed {
                    fields: vec![
                        (
                            "discord.token".into(),
                            "`[hidden]`\n`HYBRIDGE__DISCORD__TOKEN`".into()
                        ),
                        ("metrics.port".into(), "`9090`\n`default`".into()),
                    ],
                    ..answer("Settings", "", GREEN)
                },
                true
            )]
        );
    }

    #[test]
    fn reconnect_forces_a_new_session() {
        let (mut core, now) = ready_core();
        assert_eq!(
            core.handle(
                slash_with_roles("reconnect", 7, "t1", &[OPERATOR_ROLE]),
                now
            ),
            [
                reply(
                    "t1",
                    answer("Reconnect", "Reconnecting to Hypixel.", GREEN),
                    true
                ),
                Action::ReconnectMinecraft,
            ]
        );
    }

    #[test]
    fn a_forced_reconnect_tells_members() {
        let (mut core, now) = ready_core();
        core.handle(
            slash_with_roles("reconnect", 7, "t1", &[OPERATOR_ROLE]),
            now,
        );
        assert_eq!(
            core.handle(Event::Disconnected(Side::Minecraft), now),
            [
                alert(
                    "Reconnecting to Hypixel, as requested with /reconnect.",
                    YELLOW
                ),
                Action::SetReadiness(false),
                notice("The bridge is reconnecting.", YELLOW),
            ]
        );
        assert_eq!(
            without_alerts(core.handle(Event::Connected(Side::Minecraft), now)),
            [
                Action::SetReadiness(true),
                notice("The bridge is online.", GREEN),
                limbo(),
            ]
        );
        assert_eq!(
            without_alerts(core.handle(Event::Disconnected(Side::Minecraft), now)),
            [
                Action::SetReadiness(false),
                notice("The bridge is offline.", RED),
            ]
        );
    }

    #[test]
    fn a_reconnect_that_takes_too_long_becomes_an_outage() {
        let (mut core, now) = ready_core();
        let at = |s| now + Duration::from_secs(s);
        core.handle(
            slash_with_roles("reconnect", 7, "t1", &[OPERATOR_ROLE]),
            now,
        );
        core.handle(Event::Disconnected(Side::Minecraft), now);
        core.handle(Event::Disconnected(Side::Discord), at(10));
        core.handle(Event::Connected(Side::Discord), at(20));
        assert_eq!(without_alerts(core.handle(Event::Tick, at(59))), []);
        assert_eq!(
            without_alerts(core.handle(Event::Tick, at(60))),
            [notice("The bridge is offline.", RED)]
        );
        assert_eq!(without_alerts(core.handle(Event::Tick, at(61))), []);
    }

    #[test]
    fn reconnect_while_hypixel_is_down() {
        let mut core = Core::new(settings());
        let now = Instant::now();
        core.handle(Event::Connected(Side::Discord), now);
        assert_eq!(
            core.handle(
                slash_with_roles("reconnect", 7, "t1", &[OPERATOR_ROLE]),
                now
            ),
            [reply(
                "t1",
                answer(
                    "Reconnect",
                    "The bridge is already reconnecting to Hypixel.",
                    GREEN
                ),
                true
            )]
        );
    }

    #[test]
    fn status_adds_operator_details_privately() {
        let (mut core, now) = ready_core();
        core.handle(discord_with_id(1, "one"), now);
        core.handle(discord_with_id(2, "two"), now);
        assert_eq!(
            core.handle(slash_with_roles("status", 7, "t1", &[OPERATOR_ROLE]), now),
            [
                reply(
                    "t1",
                    answer("Status", "Hypixel: connected\nDiscord: connected", GREEN),
                    false
                ),
                Action::FollowUp {
                    token: "t1".into(),
                    embed: answer("Operator details", "Uptime: 0h 0m 2s\nSend queue: 1", GREEN),
                },
            ]
        );
    }

    fn reply(token: &str, embed: Embed, ephemeral: bool) -> Action {
        Action::Respond {
            interaction: interaction(token),
            response: Response::Embed { embed, ephemeral },
        }
    }

    fn answer(author: &str, description: &str, color: u32) -> Embed {
        Embed {
            author: Some(author.into()),
            icon_url: None,
            color,
            description: description.into(),
            fields: Vec::new(),
        }
    }

    // Both connections are up, and the bridge account is known.
    fn ready_core() -> (Core, Instant) {
        let (mut core, now) = connected_core();
        core.handle(Event::Connected(Side::Discord), now);
        core.handle(Event::BridgeAccount("KRISTIAAAAAAAAAN".into()), now);
        (core, now)
    }

    fn feed_online_list(core: &mut Core, now: Instant) -> Vec<Action> {
        ONLINE_LIST
            .iter()
            .flat_map(|text| core.handle(line(text), now))
            .collect()
    }

    #[test]
    fn slash_status_answers_at_once() {
        let (mut core, now) = ready_core();
        assert_eq!(
            core.handle(slash("status", 7, "t1"), now),
            [reply(
                "t1",
                answer("Status", "Hypixel: connected\nDiscord: connected", GREEN),
                false
            )]
        );
    }

    #[test]
    fn slash_online_waits_for_the_guild_list() {
        let (mut core, now) = ready_core();
        assert_eq!(
            core.handle(slash("online", 7, "t1"), now),
            [
                Action::Respond {
                    interaction: interaction("t1"),
                    response: Response::Deferred,
                },
                Action::SendInGame("g online".into()),
            ]
        );
        assert_eq!(
            feed_online_list(&mut core, now),
            [Action::EditResponse {
                token: "t1".into(),
                embed: answer(
                    "Online Members: 1 of 1",
                    "**Guild Master**: `[VIP+] KRISTIAAAAAAAAAN`",
                    GREEN
                ),
            }]
        );
    }

    #[test]
    fn slash_online_without_an_answer() {
        let (mut core, now) = ready_core();
        core.handle(slash("online", 7, "t1"), now);
        assert_eq!(
            core.handle(Event::Tick, now + Duration::from_millis(9999)),
            []
        );
        assert_eq!(
            core.handle(Event::Tick, now + Duration::from_secs(10)),
            [Action::EditResponse {
                token: "t1".into(),
                embed: answer("Online Members", "Hypixel did not answer.", RED),
            }]
        );
    }

    #[test]
    fn slash_online_while_hypixel_is_down() {
        let mut core = Core::new(settings());
        let now = Instant::now();
        core.handle(Event::Connected(Side::Discord), now);
        assert_eq!(
            core.handle(slash("online", 7, "t1"), now),
            [reply(
                "t1",
                answer(
                    "Online Members",
                    "The bridge is not connected to Hypixel.",
                    RED
                ),
                false
            )]
        );
    }

    #[test]
    fn slash_cooldown_answers_only_the_user() {
        let (mut core, now) = ready_core();
        core.handle(slash("status", 7, "t1"), now);
        let refused = reply(
            "t2",
            answer(
                "Status",
                "Wait a few seconds before you use /status again.",
                RED,
            ),
            true,
        );
        assert_eq!(
            core.handle(slash("status", 7, "t2"), now + Duration::from_secs(9)),
            [refused]
        );
        let other = core.handle(slash("status", 8, "t3"), now + Duration::from_secs(9));
        assert!(
            matches!(other.as_slice(), [Action::Respond { .. }]),
            "{other:?}"
        );
        let later = core.handle(slash("status", 7, "t4"), now + Duration::from_secs(10));
        assert_eq!(
            later,
            [reply(
                "t4",
                answer("Status", "Hypixel: connected\nDiscord: connected", GREEN),
                false
            )]
        );
    }

    #[test]
    fn game_commands_reply_in_the_same_chat_and_on_discord() {
        let (mut core, now) = ready_core();
        let mut actions = core.handle(line("Officer > [VIP] Steve [Officer]: !status"), now);
        actions.extend(core.handle(Event::Tick, now + Duration::from_secs(1)));
        let (sent, posted): (Vec<Action>, Vec<Action>) = actions
            .into_iter()
            .partition(|action| matches!(action, Action::SendInGame(_)));
        assert_eq!(
            sent,
            [Action::SendInGame(
                "oc Hypixel connected, Discord connected".into()
            )]
        );
        assert_eq!(
            posted,
            [
                embeds_to(
                    OFFICER_CHANNEL,
                    vec![embed(Some("VIP"), "Steve", GRAY, &["!status"])]
                ),
                embeds_to(
                    OFFICER_CHANNEL,
                    vec![embed(
                        None,
                        "KRISTIAAAAAAAAAN",
                        GRAY,
                        &["Hypixel connected, Discord connected"]
                    )]
                ),
            ]
        );
    }

    #[test]
    fn game_online_lists_names_in_one_line() {
        let (mut core, now) = ready_core();
        let sent = sends(core.handle(line("Guild > [VIP] Steve [Member]: !online"), now));
        assert_eq!(sent, [Action::SendInGame("g online".into())]);
        feed_online_list(&mut core, now);
        assert_eq!(
            sends(core.handle(Event::Tick, now + Duration::from_secs(1))),
            [Action::SendInGame("gc Online 1/1: KRISTIAAAAAAAAAN".into())]
        );
    }

    #[test]
    fn chat_with_a_list_dot_is_still_chat() {
        let mut core = Core::new(settings());
        assert_eq!(
            relay(&mut core, line("Guild > [VIP] Steve [Member]: hi ● there")),
            [embeds_to(
                GUILD_CHANNEL,
                vec![embed(Some("VIP"), "Steve", GRAY, &["hi ● there"])]
            )]
        );
    }

    #[test]
    fn online_timeout_starts_when_the_query_is_sent() {
        let (mut core, now) = ready_core();
        let at = |s| now + Duration::from_secs(s);
        core.handle(discord_with_id(1, "one"), now);
        core.handle(discord_with_id(2, "two"), now);
        core.handle(slash("online", 7, "t1"), now);
        let mut sent = Vec::new();
        for second in 1..=2 {
            sent.extend(sends(core.handle(Event::Tick, at(second))));
        }
        assert_eq!(
            sent,
            [gc("Alice: two"), Action::SendInGame("g online".into())]
        );
        assert_eq!(core.handle(Event::Tick, at(11)), []);
        let answered = core.handle(Event::Tick, at(12));
        assert!(
            matches!(answered.as_slice(), [Action::EditResponse { .. }]),
            "{answered:?}"
        );
    }

    #[test]
    fn unknown_slash_commands_get_a_private_error() {
        let (mut core, now) = ready_core();
        assert_eq!(
            core.handle(slash("dance", 7, "t1"), now),
            [reply(
                "t1",
                answer("Unknown command", "Hybridge has no /dance command.", RED),
                true
            )]
        );
    }

    #[test]
    fn game_commands_get_no_reply_while_the_bridge_account_cannot_speak() {
        let (mut core, now) = ready_core();
        core.handle(discord("Alice", "hi"), now);
        core.handle(line("Your mute will expire in 6d 23h 59m"), now);
        let actions = core.handle(
            line("Guild > [VIP] Steve [Member]: !status"),
            now + Duration::from_secs(2),
        );
        assert_eq!(sends(actions), []);
        let actions = core.handle(Event::Tick, now + Duration::from_secs(3));
        assert_eq!(
            actions
                .iter()
                .filter(|action| matches!(action, Action::PostEmbeds { .. }))
                .count(),
            1,
            "only Steve's line reaches Discord: {actions:?}"
        );
    }

    #[test]
    fn refused_or_unknown_game_commands_get_no_reply() {
        let (mut core, now) = ready_core();
        core.handle(line("Guild > [VIP] Steve [Member]: !status"), now);
        let again = core.handle(
            line("Guild > [VIP] Steve [Member]: !status"),
            now + Duration::from_secs(2),
        );
        assert_eq!(sends(again), []);
        let unknown = core.handle(
            line("Guild > [VIP] Steve [Member]: !dance"),
            now + Duration::from_secs(4),
        );
        assert_eq!(sends(unknown), []);
        let spaced = core.handle(
            line("Guild > [VIP] Alex [Member]: ! status"),
            now + Duration::from_secs(6),
        );
        assert_eq!(sends(spaced), []);
    }

    #[test]
    fn notices_come_after_waiting_lines() {
        let (mut core, now) = connected_core();
        core.handle(Event::Connected(Side::Discord), now);
        core.handle(line("Guild > [VIP] Steve: bye"), now);
        let steve = embeds_to(
            GUILD_CHANNEL,
            vec![embed(Some("VIP"), "Steve", GRAY, &["bye"])],
        );
        assert_eq!(
            without_alerts(core.handle(Event::Disconnected(Side::Minecraft), now)),
            [
                Action::SetReadiness(false),
                steve,
                notice("The bridge is offline.", RED),
            ]
        );
    }

    #[test]
    fn shutdown_posts_waiting_lines_first() {
        let (mut core, now) = connected_core();
        core.handle(Event::Connected(Side::Discord), now);
        core.handle(line("Guild > [VIP] Steve: last words"), now);
        assert_eq!(
            core.handle(Event::ShuttingDown, now),
            [
                alert("Hybridge is stopping.", YELLOW),
                embeds_to(
                    GUILD_CHANNEL,
                    vec![embed(Some("VIP"), "Steve", GRAY, &["last words"])],
                ),
                notice("The bridge is offline.", RED),
            ]
        );
    }

    #[test]
    fn long_runs_respect_discord_text_limits() {
        let mut core = Core::new(settings());
        let now = Instant::now();
        let text = "x".repeat(250);
        let chat = format!("Guild > Steve: {text}");
        for n in 1..=23 {
            assert_eq!(core.handle(line(&chat), now), [], "line {n}");
        }
        let lines = |count| vec![text.as_str(); count];
        assert_eq!(
            core.handle(line(&chat), now),
            [embeds_to(
                GUILD_CHANNEL,
                vec![
                    embed(None, "Steve", GRAY, &lines(16)),
                    embed(None, "Steve", GRAY, &lines(7)),
                ],
            )]
        );
        core.handle(line(&chat), now);
        assert_eq!(
            core.handle(Event::Tick, now + Duration::from_secs(1)),
            [embeds_to(
                GUILD_CHANNEL,
                vec![embed(None, "Steve", GRAY, &lines(2))]
            )]
        );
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
            author: user("Alice"),
            content: content.into(),
            reply_to: None,
            sticker: false,
            attachments: Vec::new(),
            names: MentionNames::default(),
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
    fn connected_core_with(settings: Settings) -> (Core, Instant) {
        let mut core = Core::new(settings);
        let start = Instant::now();
        core.handle(Event::Connected(Side::Minecraft), start);
        core.handle(Event::Tick, start + Duration::from_secs(1));
        (core, start + Duration::from_secs(2))
    }

    #[test]
    fn bridge_account_goes_to_limbo_on_connect() {
        let mut core = Core::new(settings());
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let steps = [
            (Event::Connected(Side::Minecraft), 0, vec![limbo()]),
            (Event::Connected(Side::Minecraft), 2000, vec![online_line()]),
            (Event::Disconnected(Side::Minecraft), 3000, vec![]),
            (Event::Connected(Side::Minecraft), 4000, vec![limbo()]),
        ];
        for (step, (event, ms, expected)) in steps.into_iter().enumerate() {
            assert_eq!(
                without_alerts(core.handle(event, at(ms))),
                expected,
                "step {step}"
            );
        }
    }

    #[test]
    fn discord_message_goes_to_guild_chat() {
        let (mut core, now) = connected_core();
        assert_eq!(
            core.handle(discord("Alice", "hello there"), now),
            [gc("Alice: hello there")]
        );
    }

    #[test]
    fn mentions_become_names() {
        let names = MentionNames {
            users: HashMap::from([(1, "Bob".into())]),
            roles: HashMap::from([(2, "Officers".into())]),
            channels: HashMap::from([(3, "general".into())]),
        };
        let cases = [
            ("user", "hi <@1>", "hi @Bob"),
            ("user with nickname form", "hi <@!1>", "hi @Bob"),
            ("role", "<@&2> look", "@Officers look"),
            ("channel", "see <#3>", "see #general"),
            ("unknown user", "hi <@9>", "hi @unknown"),
            ("unknown channel", "see <#9>", "see #unknown"),
            ("everyone stays text", "@everyone hi", "@everyone hi"),
            ("not a mention", "a <b> c <@x>", "a <b> c <@x>"),
        ];
        for (name, content, expected) in cases {
            let (mut core, now) = connected_core();
            let event = Event::DiscordMessage(Box::new(DiscordMessage {
                names: names.clone(),
                ..message(content)
            }));
            assert_eq!(
                core.handle(event, now),
                [gc(&format!("Alice: {expected}"))],
                "{name}"
            );
        }
    }

    #[test]
    fn emoji_become_names() {
        let cases = [
            ("custom emoji", "nice <:pepega:123>", "nice :pepega:"),
            ("animated custom emoji", "<a:dance:456>!", ":dance:!"),
            ("unicode emoji", "hi 😄", "hi :smile:"),
            ("emoji between letters", "a😄b", "a:smile:b"),
            ("emoji presentation", "❤️ it", ":heart: it"),
            ("skin tone", "👍🏽", ":+1:"),
            (
                "joined sequence",
                "👨\u{200d}👩\u{200d}👧",
                ":family_man_woman_girl:",
            ),
            ("flag", "🇳🇱", ":netherlands:"),
            (
                "symbols the game shows",
                "© ™ ♥ ✔ 1 # ⭐ ☕ ⚡",
                "© ™ ♥ ✔ 1 # ⭐ ☕ ⚡",
            ),
            (
                "captured: symbols that Hypixel drops",
                "✅ ❌ ❗ ⚽",
                ":white_check_mark: :x: :exclamation: :soccer:",
            ),
        ];
        for (name, content, expected) in cases {
            let (mut core, now) = connected_core();
            assert_eq!(
                core.handle(discord("Alice", content), now),
                [gc(&format!("Alice: {expected}"))],
                "{name}"
            );
        }
    }

    #[test]
    fn stickers_become_a_placeholder() {
        let cases = [
            ("sticker alone", "", "Alice: [sticker]"),
            ("sticker with text", "look", "Alice: look [sticker]"),
        ];
        for (name, content, expected) in cases {
            let (mut core, now) = connected_core();
            let event = Event::DiscordMessage(Box::new(DiscordMessage {
                sticker: true,
                ..message(content)
            }));
            assert_eq!(core.handle(event, now), [gc(expected)], "{name}");
        }
    }

    #[test]
    fn replies_name_the_target() {
        let chat = |rank: &str, name: &str| PostedEmbed {
            author: format!("{rank}{name}"),
            icon_url: Some(format!("https://mc-heads.net/avatar/{name}")),
        };
        let bridge_post = |embeds: Vec<PostedEmbed>| Reply {
            author: DiscordUser {
                display_name: "hybridge".into(),
                username: "hybridge".into(),
                bot: true,
            },
            bridge_post: Some(embeds),
        };
        let cases = [
            (
                "reply to a Discord member",
                Reply {
                    author: user("Bob"),
                    bridge_post: None,
                },
                "Alice [to] Bob: hi",
            ),
            (
                "target name is cleaned",
                Reply {
                    author: user("[Bob]"),
                    bridge_post: None,
                },
                "Alice [to] Bob: hi",
            ),
            (
                "reply to a relayed guild chat line",
                bridge_post(vec![chat("[MVP+] ", "Steve_99")]),
                "Alice [to] Steve_99: hi",
            ),
            (
                "reply to a post with one player in two embeds",
                bridge_post(vec![chat("[MVP+] ", "Steve"), chat("[MVP+] ", "Steve")]),
                "Alice [to] Steve: hi",
            ),
            (
                "reply to a post with several players",
                bridge_post(vec![chat("[MVP+] ", "Steve"), chat("", "Alex")]),
                "Alice: hi",
            ),
            (
                "reply to a command answer of the bridge",
                bridge_post(vec![PostedEmbed {
                    author: "Online Members: 1 of 1".into(),
                    icon_url: None,
                }]),
                "Alice: hi",
            ),
            (
                "reply to guild activity of the bridge",
                bridge_post(vec![PostedEmbed {
                    author: "Steve joined.".into(),
                    icon_url: Some("https://mc-heads.net/avatar/Steve".into()),
                }]),
                "Alice: hi",
            ),
            (
                "reply to another bot",
                Reply {
                    author: DiscordUser {
                        display_name: "hybridge".into(),
                        username: "hybridge".into(),
                        bot: true,
                    },
                    bridge_post: None,
                },
                "Alice [to] hybridge: hi",
            ),
        ];
        for (name, reply, expected) in cases {
            let (mut core, now) = connected_core();
            let event = Event::DiscordMessage(Box::new(DiscordMessage {
                reply_to: Some(reply),
                ..message("hi")
            }));
            assert_eq!(core.handle(event, now), [gc(expected)], "{name}");
        }
    }

    #[test]
    fn long_messages_split_into_parts() {
        let a = "a".repeat(240);
        let b = "b".repeat(20);
        let c = "c".repeat(300);
        let cases = [
            (
                "split at the last space that fits",
                format!("{a} {b}"),
                [format!("Alice: {a} ➩"), format!("➩{b}")],
            ),
            (
                "a word longer than a line",
                c.clone(),
                [format!("Alice: {}➩", &c[..243]), format!("➩{}", &c[243..])],
            ),
        ];
        for (name, content, [first, second]) in cases {
            let (mut core, now) = connected_core();
            assert_eq!(
                sends(core.handle(discord("Alice", &content), now)),
                [gc(&first)],
                "{name}"
            );
            assert_eq!(
                sends(core.handle(Event::Tick, now + Duration::from_secs(1))),
                [gc(&second)],
                "{name}"
            );
        }
    }

    // Hypixel disconnects the bridge account for a line over 256 bytes of UTF-8.
    // Pridge joins a part that ends with the marker to the next one, and shows the
    // whole message at a part that starts with the marker but does not end with it.
    #[test]
    fn middle_parts_carry_the_marker_at_both_ends() {
        let (mut core, now) = connected_core();
        let content = "e".repeat(600);
        let mut sent = sends(core.handle(discord("Alice", &content), now));
        for second in 1..=2 {
            sent.extend(sends(
                core.handle(Event::Tick, now + Duration::from_secs(second)),
            ));
        }
        assert_eq!(
            sent,
            [
                gc(&format!("Alice: {}➩", "e".repeat(243))),
                gc(&format!("➩{}➩", "e".repeat(247))),
                gc(&format!("➩{}", "e".repeat(110))),
            ]
        );
    }

    #[test]
    fn line_budget_counts_bytes() {
        let (mut core, now) = connected_core();
        let content = "é".repeat(125);
        assert_eq!(
            sends(core.handle(discord("Alice", &content), now)),
            [gc(&format!("Alice: {}➩", "é".repeat(121)))]
        );
        assert_eq!(
            sends(core.handle(Event::Tick, now + Duration::from_secs(1))),
            [gc(&format!("➩{}", "é".repeat(4)))]
        );
    }

    #[test]
    fn a_link_keeps_its_placeholder_on_a_full_line() {
        let (mut core, now) = connected_core_with(Settings {
            link_encoder: LinkEncoder::Placeholder,
            ..settings()
        });
        let text = "d".repeat(246);
        let content = format!("{text} https://example.com");
        let mut sent = sends(core.handle(discord("Alice", &content), now));
        sent.extend(sends(
            core.handle(Event::Tick, now + Duration::from_secs(1)),
        ));
        assert_eq!(
            sent,
            [
                gc(&format!("Alice: {}➩", "d".repeat(243))),
                gc("➩ddd [link]"),
            ]
        );
    }

    #[test]
    fn a_message_that_fills_one_line_stays_whole() {
        let (mut core, now) = connected_core();
        let text = "d".repeat(246);
        let sent = core.handle(discord("Alice", &text), now);
        assert_eq!(sent, [gc(&format!("Alice: {text}"))]);
        assert_eq!(format!("gc Alice: {text}").len(), 256);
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

    #[test]
    fn links_become_pridge_tokens() {
        for (url, token) in PRIDGE_VECTORS {
            let (mut core, now) = connected_core();
            assert_eq!(
                core.handle(discord("Alice", url), now),
                [gc(&format!("Alice: [LINK]({token})"))],
                "{url}"
            );
        }
    }

    #[test]
    fn tracking_parameters_are_removed() {
        let cases = [
            (
                "si",
                "https://youtu.be/dQw4w9WgXcQ?si=Xy12abCD",
                "bÖ3Ì|Rн-kœ7ĉÙмÕvь8PfäPOçчe8эXкYŒьznBngἳыć",
            ),
            (
                "utm parameters around a real one",
                "https://example.com/a?utm_source=x&id=5&utm_medium=y",
                "ÕaòŸä}йцaё]q7D1œjoдἱWйûἰeлuἶмèд+ьÑтVôй",
            ),
            (
                "fbclid before a fragment",
                "https://example.com/a?fbclid=IwAR0#top",
                "QZйюэÖmÛнóἲj[6ἵDWvpцйâдyt|s2ä%qćè{ùÿć",
            ),
            (
                "Discord attachment parameters stay",
                PRIDGE_VECTORS[3].0,
                PRIDGE_VECTORS[3].1,
            ),
        ];
        for (name, url, token) in cases {
            let (mut core, now) = connected_core();
            assert_eq!(
                core.handle(discord("Alice", url), now),
                [gc(&format!("Alice: [LINK]({token})"))],
                "{name}"
            );
        }
    }

    #[test]
    fn none_encoder_writes_placeholders_at_the_end() {
        let attachment = |url: &str, content_type: &str| Attachment {
            url: url.into(),
            content_type: Some(content_type.into()),
        };
        let cases = [
            (
                "link in the text",
                "see https://example.com now",
                vec![],
                "Alice: see now [link]",
            ),
            (
                "tenor gif",
                "https://tenor.com/view/cat-dance-gif-12345",
                vec![],
                "Alice: [image]",
            ),
            (
                "image file",
                "https://example.com/cat.PNG?x=1",
                vec![],
                "Alice: [image]",
            ),
            (
                "attachments after the links in the text",
                "here https://example.com",
                vec![
                    attachment(
                        "https://cdn.discordapp.com/attachments/1/2/cat",
                        "image/png",
                    ),
                    attachment(
                        "https://cdn.discordapp.com/attachments/1/3/notes",
                        "application/pdf",
                    ),
                ],
                "Alice: here [link] [image] [link]",
            ),
        ];
        for (name, content, attachments, expected) in cases {
            let (mut core, now) = connected_core_with(Settings {
                link_encoder: LinkEncoder::Placeholder,
                ..settings()
            });
            let event = Event::DiscordMessage(Box::new(DiscordMessage {
                attachments,
                ..message(content)
            }));
            assert_eq!(core.handle(event, now), [gc(expected)], "{name}");
        }
    }

    #[test]
    fn links_in_discord_markup_never_go_out_raw() {
        let cases = [
            (
                "link without embed",
                "<https://example.com> nice",
                "Alice: nice [link]",
            ),
            (
                "masked link",
                "see [my site](https://example.com)",
                "Alice: see [my site] [link]",
            ),
            ("spoiler", "||https://example.com||", "Alice: [link]"),
            (
                "in parentheses",
                "(https://example.com) ok",
                "Alice: ok [link]",
            ),
            (
                "two links in one word",
                "https://a.com|https://b.com",
                "Alice: [link] [link]",
            ),
        ];
        for (name, content, expected) in cases {
            let (mut core, now) = connected_core_with(Settings {
                link_encoder: LinkEncoder::Placeholder,
                ..settings()
            });
            assert_eq!(
                core.handle(discord("Alice", content), now),
                [gc(expected)],
                "{name}"
            );
        }
    }

    #[test]
    fn links_fit_on_the_last_line_or_become_placeholders() {
        let [example, tenor, youtube, discord_image] = [0, 1, 2, 3].map(|i| PRIDGE_VECTORS[i]);
        let a = "a".repeat(200);
        let b = "b".repeat(240);
        let c = "c".repeat(20);
        let x = "x".repeat(187);
        let cases = [
            (
                "one line with the links that fit",
                format!("hi {} {} {}", discord_image.0, youtube.0, tenor.0),
                vec![format!(
                    "Alice: hi [LINK]({}) [link] [image]",
                    discord_image.1
                )],
            ),
            (
                "a link too long for the line",
                format!("{a} {}", discord_image.0),
                vec![format!("Alice: {a} [image]")],
            ),
            (
                "only text splits",
                format!("{b} {c} {}", example.0),
                vec![
                    format!("Alice: {b} ➩"),
                    format!("➩{c} [LINK]({})", example.1),
                ],
            ),
            (
                "a link leaves room for the placeholder of the next",
                format!("{x} {} {}", example.0, tenor.0),
                vec![format!("Alice: {x} [link] [image]")],
            ),
        ];
        for (name, content, expected) in cases {
            let (mut core, now) = connected_core();
            let mut sent = sends(core.handle(discord("Alice", &content), now));
            sent.extend(sends(
                core.handle(Event::Tick, now + Duration::from_secs(1)),
            ));
            let expected: Vec<Action> = expected.iter().map(|line| gc(line)).collect();
            assert_eq!(sent, expected, "{name}");
        }
    }

    #[test]
    fn links_keep_the_parentheses_of_their_path() {
        let url = "https://en.wikipedia.org/wiki/Rust_(programming_language)";
        let token = "шLнöGFRćhDJöjtŒOLDёDgN|gOuзя|êцYcągYÏSçюἰĉ7ŸÌOщnüfiчNpÛъуÑчжOÙгmчiggз";
        let cases = [
            ("bare", url.to_string(), format!("Alice: [LINK]({token})")),
            (
                "masked",
                format!("[Rust]({url})"),
                format!("Alice: [Rust] [LINK]({token})"),
            ),
            (
                "in parentheses",
                format!("({url})"),
                format!("Alice: [LINK]({token})"),
            ),
        ];
        for (name, content, expected) in cases {
            let (mut core, now) = connected_core();
            assert_eq!(
                core.handle(discord("Alice", &content), now),
                [gc(&expected)],
                "{name}"
            );
        }
    }

    #[test]
    fn officer_relay_channel_goes_to_officer_chat() {
        let (mut core, now) = connected_core();
        let message = Event::DiscordMessage(Box::new(DiscordMessage {
            channel: OFFICER_CHANNEL,
            ..message("hello officers")
        }));
        assert_eq!(
            core.handle(message, now),
            [Action::SendInGame("oc Alice: hello officers".into())]
        );
    }

    #[test]
    fn no_officer_relay_without_an_officer_channel() {
        let mut core = Core::new(Settings {
            officer_channel: None,
            ..settings()
        });
        let now = Instant::now();
        assert_eq!(
            core.handle(line("Officer > [VIP] Steve [Officer]: hi"), now),
            []
        );
    }

    #[test]
    fn author_names_lose_separators() {
        let cases = [
            ("plain name", "Alice", "Alice"),
            ("colon", "Ali:ce", "Alice"),
            ("guillemet", "Ali»ce", "Alice"),
            ("angle bracket", "Ali>ce", "Alice"),
            ("square brackets", "[Mod] Alice", "Mod Alice"),
            ("all separators", "[a]:b»c>d", "abcd"),
            ("only separators", "[»>:]", "alice"),
            ("space left at the end", "Alice ]", "Alice"),
            ("only spaces left", "[ ]", "alice"),
        ];
        for (name, author, expected) in cases {
            let (mut core, now) = connected_core();
            assert_eq!(
                core.handle(discord(author, "hi"), now),
                [gc(&format!("{expected}: hi"))],
                "{name}"
            );
        }
    }

    #[test]
    fn send_queue_keeps_a_second_between_commands() {
        let mut core = Core::new(settings());
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let [one, two] = [1, 2].map(|id| NonZeroU64::new(id).unwrap());
        let steps = [
            (Event::Connected(Side::Minecraft), 0, vec![limbo()]),
            (discord_with_id(1, "one"), 10, vec![waiting(one)]),
            (discord_with_id(2, "two"), 20, vec![waiting(two)]),
            (Event::Tick, 999, vec![]),
            (Event::Tick, 1000, vec![online_line()]),
            (Event::Tick, 1999, vec![]),
            (Event::Tick, 2000, vec![gc("Alice: one"), not_waiting(one)]),
            (Event::Tick, 2500, vec![]),
            (Event::Tick, 3100, vec![gc("Alice: two"), not_waiting(two)]),
            (Event::Tick, 6000, vec![]),
            (discord_with_id(3, "three"), 6000, vec![gc("Alice: three")]),
        ];
        for (step, (event, ms, expected)) in steps.into_iter().enumerate() {
            assert_eq!(
                without_alerts(core.handle(event, at(ms))),
                expected,
                "step {step}"
            );
        }
    }

    #[test]
    fn send_queue_waits_for_minecraft() {
        let mut core = Core::new(settings());
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let [one, two] = [1, 2].map(|id| NonZeroU64::new(id).unwrap());
        let steps = [
            (discord_with_id(1, "one"), 0, vec![waiting(one)]),
            (Event::Tick, 2000, vec![]),
            (Event::Connected(Side::Minecraft), 3000, vec![limbo()]),
            (Event::Tick, 4000, vec![online_line()]),
            (Event::Tick, 5000, vec![gc("Alice: one"), not_waiting(one)]),
            (Event::Disconnected(Side::Minecraft), 5100, vec![]),
            (discord_with_id(2, "two"), 6000, vec![waiting(two)]),
            (Event::Tick, 7000, vec![]),
        ];
        for (step, (event, ms, expected)) in steps.into_iter().enumerate() {
            assert_eq!(
                without_alerts(core.handle(event, at(ms))),
                expected,
                "step {step}"
            );
        }
    }

    #[test]
    fn bridge_account_lines_stay_in_the_game() {
        let mut core = Core::new(settings());
        let now = Instant::now();
        let steps = [
            (Event::BridgeAccount("KRISTIAAAAAAAAAN".into()), vec![]),
            (
                line("Guild > [VIP+] KRISTIAAAAAAAAAN [GM]: Alice: hello"),
                vec![Action::SetAccountState(AccountState::Speaking)],
            ),
            (
                line("Officer > [VIP+] KRISTIAAAAAAAAAN [GM]: Alice: hello"),
                vec![],
            ),
            (line("Guild > [MVP+] Steve [Officer]: hello"), vec![]),
        ];
        for (step, (event, expected)) in steps.into_iter().enumerate() {
            assert_eq!(core.handle(event, now), expected, "step {step}");
        }
        assert_eq!(
            core.handle(Event::Tick, now + Duration::from_secs(1)),
            [embeds_to(
                GUILD_CHANNEL,
                vec![embed(Some("MVP+"), "Steve", GRAY, &["hello"])]
            )]
        );
    }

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
            .filter(|action| !matches!(action, Action::Alert(_)))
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

    #[test]
    fn waiting_messages_get_an_hourglass() {
        let (mut core, now) = connected_core();
        let at = |ms| now + Duration::from_millis(ms);
        let two = NonZeroU64::new(2).unwrap();
        let steps = [
            (discord_with_id(1, "one"), 0, vec![gc("Alice: one")]),
            (discord_with_id(2, "two"), 10, vec![waiting(two)]),
            (Event::Tick, 1000, vec![gc("Alice: two"), not_waiting(two)]),
        ];
        for (step, (event, ms, expected)) in steps.into_iter().enumerate() {
            assert_eq!(core.handle(event, at(ms)), expected, "step {step}");
        }
    }

    #[test]
    fn hourglass_stays_until_the_last_part_is_sent() {
        let (mut core, now) = connected_core();
        let a = "a".repeat(240);
        let b = "b".repeat(20);
        assert_eq!(
            core.handle(discord("Alice", &format!("{a} {b}")), now),
            [gc(&format!("Alice: {a} ➩")), waiting(MESSAGE_ID)]
        );
        assert_eq!(
            core.handle(Event::Tick, now + Duration::from_secs(1)),
            [gc(&format!("➩{b}")), not_waiting(MESSAGE_ID)]
        );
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

    #[test]
    fn rejected_messages_get_a_cross() {
        for reply in REJECTIONS {
            let (mut core, now) = connected_core();
            core.handle(discord("Alice", "hi"), now);
            let reactions: Vec<Action> = core
                .handle(line(reply), now)
                .into_iter()
                .filter(|action| matches!(action, Action::AddReaction { .. }))
                .collect();
            assert_eq!(reactions, [rejected(MESSAGE_ID)], "{reply}");
        }
    }

    #[test]
    fn rejections_inside_a_framed_reply() {
        let dashes = "-----------------------------------------------------";
        let cases = [
            (
                "guild error",
                format!("{dashes}\nYou must be in a guild to use this command!\n{dashes}"),
                Some(AccountState::OutsideGuild),
            ),
            (
                "mute notice",
                format!(
                    "{dashes}\nYou are currently muted for Inappropriate Content.\nYour mute will expire in 6d 23h 59m\n\nFind out more here: www.hypixel.net/mutes\nMute ID: #12345678\n{dashes}"
                ),
                Some(AccountState::Muted),
            ),
            (
                "guild mute",
                format!("{dashes}\nYou're currently guild muted for 59m 59s!\n{dashes}"),
                Some(AccountState::Muted),
            ),
        ];
        for (name, packet, state) in cases {
            let (mut core, now) = connected_core();
            core.handle(discord("Alice", "hi"), now);
            let actions = core.handle(line(&packet), now);
            assert_eq!(actions.first(), Some(&rejected(MESSAGE_ID)), "{name}");
            assert_eq!(
                actions.last(),
                state.map(Action::SetAccountState).as_ref(),
                "{name}"
            );
        }
    }

    #[test]
    fn a_rejected_part_drops_the_rest_of_the_message() {
        let (mut core, now) = connected_core();
        let content = format!("{} {}", "a".repeat(240), "b".repeat(20));
        core.handle(discord("Alice", &content), now);
        assert_eq!(
            core.handle(line("You cannot say the same message twice!"), now),
            [rejected(MESSAGE_ID), not_waiting(MESSAGE_ID)]
        );
        assert_eq!(core.handle(Event::Tick, now + Duration::from_secs(1)), []);
    }

    #[test]
    fn a_rejection_blames_only_the_last_undelivered_message() {
        let mut core = Core::new(settings());
        let start = Instant::now();
        let at = |s| start + Duration::from_secs(s);
        let two = NonZeroU64::new(2).unwrap();
        let repeat = "You cannot say the same message twice!";
        let steps = [
            (Event::BridgeAccount("KRISTIAAAAAAAAAN".into()), 0, vec![]),
            (Event::Connected(Side::Minecraft), 0, vec![limbo()]),
            (line(repeat), 0, vec![]),
            (Event::Tick, 1, vec![online_line()]),
            (discord_with_id(1, "one"), 2, vec![gc("Alice: one")]),
            (
                line("Guild > [VIP+] KRISTIAAAAAAAAAN [GM]: Alice: one"),
                2,
                vec![Action::SetAccountState(AccountState::Speaking)],
            ),
            (line(repeat), 2, vec![]),
            (discord_with_id(2, "two"), 3, vec![gc("Alice: two")]),
            (line(repeat), 3, vec![rejected(two)]),
            (line(repeat), 3, vec![]),
            (Event::Tick, 4, vec![]),
        ];
        for (step, (event, s, expected)) in steps.into_iter().enumerate() {
            assert_eq!(
                without_alerts(core.handle(event, at(s))),
                expected,
                "step {step}"
            );
        }
    }

    fn censored(id: u64, emoji: &'static str) -> Action {
        Action::AddReaction {
            channel: GUILD_CHANNEL,
            message: NonZeroU64::new(id).unwrap(),
            emoji,
        }
    }

    #[test]
    fn censor_reactions_vary_by_message() {
        for (id, emoji) in [(9, "🫢"), (10, "🤐"), (13, "👀"), (17, "🪤")] {
            let (mut core, now) = connected_core_with(Settings {
                blocked_words: vec!["bad".into()],
                ..settings()
            });
            let actions = core.handle(discord_with_id(id, "bad"), now);
            assert_eq!(actions.first(), Some(&censored(id, emoji)), "{id}");
        }
    }

    #[test]
    fn blocked_words_are_censored() {
        let cases = [
            (
                "word in any case",
                "Alice",
                "this is Bad!",
                Some("Alice: this is [censored]!"),
            ),
            (
                "phrase across spaces",
                "Alice",
                "it is VERY   bad ok",
                Some("Alice: it is [censored] ok"),
            ),
            (
                "every match",
                "Alice",
                "bad, bad",
                Some("Alice: [censored], [censored]"),
            ),
            (
                "word in the author name",
                "Bad Person",
                "hello",
                Some("censored Person: hello"),
            ),
            (
                "word hidden by separators",
                "b:a:d",
                "hello",
                Some("censored: hello"),
            ),
            ("part of a longer word", "Alice", "nice badge", None),
        ];
        for (name, author, content, censored_line) in cases {
            let (mut core, now) = connected_core_with(Settings {
                blocked_words: vec!["bad".into(), "Very Bad".into()],
                ..settings()
            });
            let expected = match censored_line {
                Some(text) => vec![censored(1000, "🤐"), gc(text)],
                None => vec![gc(&format!("{author}: {content}"))],
            };
            assert_eq!(
                core.handle(discord(author, content), now),
                expected,
                "{name}"
            );
        }
    }

    #[test]
    fn a_blocked_username_is_censored_when_it_stands_in_for_the_name() {
        let (mut core, now) = connected_core_with(Settings {
            blocked_words: vec!["alice".into()],
            ..settings()
        });
        assert_eq!(
            core.handle(discord("[]", "hi"), now),
            [censored(1000, "🤐"), gc("censored: hi")]
        );
    }

    #[test]
    fn blocked_words_in_a_reply_target_are_censored() {
        for target in ["Bad Bob", "B:a:d Bob"] {
            let (mut core, now) = connected_core_with(Settings {
                blocked_words: vec!["bad".into()],
                ..settings()
            });
            let event = Event::DiscordMessage(Box::new(DiscordMessage {
                reply_to: Some(Reply {
                    author: user(target),
                    bridge_post: None,
                }),
                ..message("hi")
            }));
            assert_eq!(
                core.handle(event, now),
                [censored(1000, "🤐"), gc("Alice [to] censored Bob: hi")],
                "{target}"
            );
        }
    }

    #[test]
    fn a_muted_bridge_account_raises_one_alert() {
        let mut core = Core::new(settings());
        let start = Instant::now();
        let at = |s| start + Duration::from_secs(s);
        let [one, two] = [1, 2].map(|id| NonZeroU64::new(id).unwrap());
        let mute = "Your mute will expire in 6d 23h 59m";
        let steps = [
            (Event::BridgeAccount("KRISTIAAAAAAAAAN".into()), 0, vec![]),
            (
                Event::Connected(Side::Minecraft),
                0,
                vec![alert("Connected to Hypixel.", GREEN), limbo()],
            ),
            (Event::Tick, 1, vec![online_line()]),
            (discord_with_id(1, "one"), 2, vec![gc("Alice: one")]),
            (
                line(mute),
                2,
                vec![
                    rejected(one),
                    alert(
                        &format!(
                            "The bridge account is muted, so Discord messages do not reach the game. Hypixel says: {mute}"
                        ),
                        RED,
                    ),
                    Action::SetAccountState(AccountState::Muted),
                ],
            ),
            (
                line("Guild > [MVP+] Steve [Officer]: still here"),
                2,
                vec![],
            ),
            (
                discord_with_id(2, "two"),
                3,
                vec![
                    embeds_to(
                        GUILD_CHANNEL,
                        vec![embed(Some("MVP+"), "Steve", GRAY, &["still here"])],
                    ),
                    gc("Alice: two"),
                ],
            ),
            (line(mute), 3, vec![rejected(two)]),
            (discord_with_id(3, "three"), 4, vec![gc("Alice: three")]),
            (
                line("Guild > [VIP+] KRISTIAAAAAAAAAN [GM]: Alice: three"),
                4,
                vec![
                    alert("The bridge account can speak again.", GREEN),
                    Action::SetAccountState(AccountState::Speaking),
                ],
            ),
        ];
        for (step, (event, s, expected)) in steps.into_iter().enumerate() {
            assert_eq!(core.handle(event, at(s)), expected, "step {step}");
        }
    }

    #[test]
    fn a_muted_bridge_account_checks_again_every_five_minutes() {
        let mut core = Core::new(settings());
        let start = Instant::now();
        let at = |s| start + Duration::from_secs(s);
        let mute = "Your mute will expire in 6d 23h 59m";
        core.handle(Event::BridgeAccount("KRISTIAAAAAAAAAN".into()), at(0));
        core.handle(Event::Connected(Side::Minecraft), at(0));
        core.handle(Event::Tick, at(1));
        core.handle(line(mute), at(1));
        assert_eq!(sends(core.handle(Event::Tick, at(300))), []);
        assert_eq!(sends(core.handle(Event::Tick, at(301))), [online_line()]);
        core.handle(line(mute), at(301));
        assert_eq!(sends(core.handle(Event::Tick, at(600))), []);
        assert_eq!(sends(core.handle(Event::Tick, at(601))), [online_line()]);
        assert_eq!(
            core.handle(
                line("Guild > [VIP+] KRISTIAAAAAAAAAN [GM]: The bridge is online."),
                at(601)
            ),
            [
                alert("The bridge account can speak again.", GREEN),
                Action::SetAccountState(AccountState::Speaking),
            ]
        );
        assert_eq!(sends(core.handle(Event::Tick, at(901))), []);
        let answer = sends(core.handle(line("Guild > [VIP] Steve [Member]: !status"), at(902)));
        assert_eq!(answer.len(), 1, "{answer:?}");
    }

    fn online_line() -> Action {
        gc("The bridge is online.")
    }

    #[test]
    fn each_login_sends_the_online_line_after_limbo() {
        let mut core = Core::new(settings());
        let start = Instant::now();
        assert_eq!(
            sends(core.handle(Event::Connected(Side::Minecraft), start)),
            [limbo()]
        );
        assert_eq!(
            sends(core.handle(Event::Tick, start + Duration::from_secs(1))),
            [online_line()]
        );
    }

    #[test]
    fn the_answer_to_the_online_line_shows_the_account_state() {
        let echo = "Guild > [VIP+] KRISTIAAAAAAAAAN [GM]: The bridge is online.";
        let cases = [
            ("echo", echo, AccountState::Speaking),
            (
                "repeat after a quick restart",
                "You cannot say the same message twice!",
                AccountState::Speaking,
            ),
            (
                "mute",
                "Your mute will expire in 6d 23h 59m",
                AccountState::Muted,
            ),
            (
                "outside a guild",
                "You must be in a guild to use this command!",
                AccountState::OutsideGuild,
            ),
        ];
        for (name, reply, state) in cases {
            let mut core = Core::new(settings());
            let start = Instant::now();
            core.handle(Event::BridgeAccount("KRISTIAAAAAAAAAN".into()), start);
            core.handle(Event::Connected(Side::Minecraft), start);
            core.handle(Event::Tick, start + Duration::from_secs(1));
            let actions = core.handle(line(reply), start + Duration::from_secs(1));
            assert!(
                actions.contains(&Action::SetAccountState(state)),
                "{name}: {actions:?}"
            );
        }
    }

    #[test]
    fn a_repeat_of_a_discord_message_is_only_a_rejection() {
        let (mut core, now) = ready_core();
        core.handle(discord("Alice", "hi"), now);
        assert_eq!(
            core.handle(line("You cannot say the same message twice!"), now),
            [rejected(MESSAGE_ID)]
        );
    }

    #[test]
    fn the_first_delivered_message_sets_the_state_quietly() {
        let (mut core, now) = ready_core();
        core.handle(discord("Alice", "hi"), now);
        assert_eq!(
            core.handle(line("Guild > [VIP+] KRISTIAAAAAAAAAN [GM]: Alice: hi"), now),
            [Action::SetAccountState(AccountState::Speaking)]
        );
        assert_eq!(
            core.handle(line("Guild > [VIP+] KRISTIAAAAAAAAAN [GM]: Alice: hi"), now),
            []
        );
    }

    #[test]
    fn a_bridge_account_outside_the_guild_raises_an_alert() {
        let (mut core, now) = connected_core();
        core.handle(discord("Alice", "hi"), now);
        let reply = "You must be in a guild to use this command!";
        assert_eq!(
            core.handle(line(reply), now),
            [
                rejected(MESSAGE_ID),
                alert(
                    &format!(
                        "The bridge account is not in a guild, so Discord messages do not reach the game. Hypixel says: {reply}"
                    ),
                    RED,
                ),
                Action::SetAccountState(AccountState::OutsideGuild),
            ]
        );
    }

    #[test]
    fn line_breaks_become_spaces() {
        let (mut core, now) = connected_core();
        assert_eq!(
            core.handle(discord("Alice", "one\ntwo\r\nthree"), now),
            [gc("Alice: one two three")]
        );
    }

    #[test]
    fn discord_messages_that_stay_on_discord() {
        let other_channel = NonZeroU64::new(7).unwrap();
        let cases = [
            (
                "a Discord bot, such as the bridge's own posts",
                Event::DiscordMessage(Box::new(DiscordMessage {
                    author: DiscordUser {
                        display_name: "hybridge".into(),
                        username: "hybridge".into(),
                        bot: true,
                    },
                    ..message("**Steve**: hi")
                })),
            ),
            (
                "another channel",
                Event::DiscordMessage(Box::new(DiscordMessage {
                    channel: other_channel,
                    ..message("hi")
                })),
            ),
            ("no text and nothing attached", discord("Alice", "")),
            ("only spaces", discord("Alice", "  ")),
        ];
        for (name, event) in cases {
            let (mut core, now) = connected_core();
            assert_eq!(core.handle(event, now), [], "{name}");
        }
    }

    #[test]
    fn shutdown_announces_offline_while_ready() {
        let (mut core, now) = connected_core();
        core.handle(Event::Connected(Side::Discord), now);
        assert_eq!(
            core.handle(Event::ShuttingDown, now),
            [
                alert("Hybridge is stopping.", YELLOW),
                notice("The bridge is offline.", RED)
            ]
        );
        let (mut core, now) = connected_core();
        assert_eq!(
            core.handle(Event::ShuttingDown, now),
            [alert("Hybridge is stopping.", YELLOW)]
        );
    }

    #[test]
    fn connection_changes_raise_alerts() {
        let mut core = Core::new(settings());
        let now = Instant::now();
        let alerts = |actions: Vec<Action>| -> Vec<Action> {
            actions
                .into_iter()
                .filter(|action| matches!(action, Action::Alert(_)))
                .collect()
        };
        let steps = [
            (
                Event::Connected(Side::Discord),
                vec![alert("Connected to Discord.", GREEN)],
            ),
            (Event::Connected(Side::Discord), vec![]),
            (
                Event::Connected(Side::Minecraft),
                vec![alert("Connected to Hypixel.", GREEN)],
            ),
            (
                Event::Problem("Hypixel closed the connection: You were kicked for spam.".into()),
                vec![alert(
                    "Hypixel closed the connection: You were kicked for spam.",
                    RED,
                )],
            ),
            (
                Event::Disconnected(Side::Minecraft),
                vec![alert("Disconnected from Hypixel.", RED)],
            ),
            (Event::Disconnected(Side::Minecraft), vec![]),
            (
                Event::Disconnected(Side::Discord),
                vec![alert("Disconnected from Discord.", RED)],
            ),
        ];
        for (step, (event, expected)) in steps.into_iter().enumerate() {
            assert_eq!(alerts(core.handle(event, now)), expected, "step {step}");
        }
    }

    #[test]
    fn the_login_prompt_goes_only_to_the_admin_channel() {
        let mut core = Core::new(settings());
        assert_eq!(
            core.handle(
                Event::LoginPrompt("https://www.microsoft.com/link?otc=ABCD1234".into()),
                Instant::now()
            ),
            [Action::Alert(Embed {
                author: Some("Microsoft login".into()),
                icon_url: None,
                color: YELLOW,
                description:
                    "Log in the bridge account here: https://www.microsoft.com/link?otc=ABCD1234"
                        .into(),
                fields: Vec::new(),
            })]
        );
    }

    #[test]
    fn shutdown_marks_queued_messages_as_not_sent() {
        let (mut core, now) = connected_core();
        let two = NonZeroU64::new(2).unwrap();
        core.handle(discord_with_id(1, "one"), now);
        core.handle(discord_with_id(2, "two"), now);
        assert_eq!(
            core.handle(Event::ShuttingDown, now),
            [
                alert("Hybridge is stopping.", YELLOW),
                rejected(two),
                not_waiting(two)
            ]
        );
    }

    #[test]
    fn readiness_needs_both_connections() {
        let mut core = Core::new(settings());
        let start = Instant::now();
        let steps = [
            (Event::Connected(Side::Minecraft), vec![]),
            (
                Event::Connected(Side::Discord),
                vec![
                    Action::SetReadiness(true),
                    notice("The bridge is online.", GREEN),
                ],
            ),
            (Event::Connected(Side::Discord), vec![]),
            (
                Event::Disconnected(Side::Minecraft),
                vec![
                    Action::SetReadiness(false),
                    notice("The bridge is offline.", RED),
                ],
            ),
            (Event::Disconnected(Side::Discord), vec![]),
            (Event::Connected(Side::Minecraft), vec![]),
            (
                Event::Connected(Side::Discord),
                vec![
                    Action::SetReadiness(true),
                    notice("The bridge is online.", GREEN),
                ],
            ),
            (
                Event::Disconnected(Side::Discord),
                vec![Action::SetReadiness(false)],
            ),
        ];
        for (step, (event, expected)) in steps.into_iter().enumerate() {
            let now = start + Duration::from_secs(step as u64);
            assert_eq!(
                without_sends(without_alerts(core.handle(event, now))),
                expected,
                "step {step}"
            );
        }
    }
}
