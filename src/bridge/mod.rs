mod chat_line;
mod in_game;
mod links;

use std::collections::{HashMap, HashSet, VecDeque};
use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use chat_line::{Chat, ChatLine, Rejection};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Side {
    Minecraft,
    Discord,
}

#[derive(Debug, PartialEq)]
pub enum Event {
    ChatLine(String),
    Connected(Side),
    Disconnected(Side),
    BridgeAccount(String),
    Tick,
    ShuttingDown,
    DiscordMessage(Box<DiscordMessage>),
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
    pub content: String,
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
    Post {
        channel: NonZeroU64,
        content: String,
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
    Alert(String),
    SetAccountState(AccountState),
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

const ONLINE: &str = "🟢 The bridge is online.";
const OFFLINE: &str = "🔴 The bridge is offline.";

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
    pub link_encoder: LinkEncoder,
    pub blocked_words: Vec<String>,
}

// Hypixel publishes no chat rate limit, so this is a cautious guess.
const SEND_INTERVAL: Duration = Duration::from_secs(1);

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
    account_state: AccountState,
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
            account_state: AccountState::Speaking,
        }
    }

    pub fn handle(&mut self, event: Event, now: Instant) -> Vec<Action> {
        let mut actions = self.apply(event);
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

    fn apply(&mut self, event: Event) -> Vec<Action> {
        match event {
            Event::ChatLine(line) => match chat_line::parse(&line) {
                Some(ChatLine::Message { name, .. })
                    if self.bridge_account.as_ref() == Some(&name) =>
                {
                    self.in_flight = None;
                    self.set_account_state(AccountState::Speaking, "")
                }
                // Hypixel answers a send at once, so a rejection belongs to the last send.
                Some(ChatLine::Rejected(rejection)) => {
                    let mut actions = self.reject_in_flight();
                    let state = match rejection {
                        Rejection::Message => None,
                        Rejection::Muted => Some(AccountState::Muted),
                        Rejection::OutsideGuild => Some(AccountState::OutsideGuild),
                    };
                    if let Some(state) = state {
                        actions.extend(self.set_account_state(state, &line));
                    }
                    actions
                }
                Some(ChatLine::Message {
                    chat,
                    name,
                    message,
                }) => self
                    .relay_channel(chat)
                    .map(|channel| Action::Post {
                        channel,
                        content: relay_text(&name, &message),
                    })
                    .into_iter()
                    .collect(),
                None => vec![],
            },
            Event::Connected(side) => self.set_connection(side, true),
            Event::Disconnected(side) => self.set_connection(side, false),
            Event::BridgeAccount(name) => {
                self.bridge_account = Some(name);
                vec![]
            }
            Event::Tick => vec![],
            Event::ShuttingDown if self.minecraft_up && self.discord_up => {
                vec![self.notice(OFFLINE)]
            }
            Event::ShuttingDown => vec![],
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

    fn set_account_state(&mut self, state: AccountState, reply: &str) -> Vec<Action> {
        if state == self.account_state {
            return vec![];
        }
        self.account_state = state;
        let alert = match state {
            AccountState::Speaking => "The bridge account can speak again.".to_string(),
            AccountState::Muted => format!(
                "The bridge account is muted, so Discord messages do not reach the game. Hypixel says: {reply}"
            ),
            AccountState::OutsideGuild => format!(
                "The bridge account is not in a guild, so Discord messages do not reach the game. Hypixel says: {reply}"
            ),
        };
        vec![Action::Alert(alert), Action::SetAccountState(state)]
    }

    fn notice(&self, text: &str) -> Action {
        Action::Post {
            channel: self.settings.guild_channel,
            content: text.into(),
        }
    }

    fn set_connection(&mut self, side: Side, up: bool) -> Vec<Action> {
        let was_ready = self.minecraft_up && self.discord_up;
        if side == Side::Minecraft && up && !self.minecraft_up {
            // Limbo has no lobby chat, so the chat lines are mostly guild chat.
            self.send_queue.push_front(Outgoing {
                text: "limbo".into(),
                origin: None,
                last_part: true,
            });
        }
        match side {
            Side::Minecraft => self.minecraft_up = up,
            Side::Discord => self.discord_up = up,
        }
        let ready = self.minecraft_up && self.discord_up;
        match (was_ready, ready) {
            (false, true) => vec![Action::SetReadiness(true), self.notice(ONLINE)],
            // Without Discord, the notice cannot reach the relay channel.
            (true, false) if self.discord_up => {
                vec![Action::SetReadiness(false), self.notice(OFFLINE)]
            }
            (true, false) => vec![Action::SetReadiness(false)],
            _ => vec![],
        }
    }
}

// Minecraft names may contain "_", which Discord would read as italics.
fn relay_text(name: &str, message: &str) -> String {
    format!("**{}**: {message}", name.replace('_', "\\_"))
}

fn relayed_player(post: &str) -> Option<String> {
    let (name, _) = post.strip_prefix("**")?.split_once("**: ")?;
    Some(name.replace("\\_", "_"))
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
            link_encoder: LinkEncoder::Pridge,
            blocked_words: Vec::new(),
        }
    }

    fn officer(content: &str) -> Action {
        Action::Post {
            channel: OFFICER_CHANNEL,
            content: content.into(),
        }
    }

    fn guild(content: &str) -> Action {
        Action::Post {
            channel: GUILD_CHANNEL,
            content: content.into(),
        }
    }

    fn line(text: &str) -> Event {
        Event::ChatLine(text.into())
    }

    #[test]
    fn chat_lines() {
        let cases = [
            (
                "captured: own guild chat line",
                "Guild > [VIP+] KRISTIAAAAAAAAAN [GM]: hybridge test 1795900973: guild chat at 10:30",
                vec![guild(
                    "**KRISTIAAAAAAAAAN**: hybridge test 1795900973: guild chat at 10:30",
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
                vec![guild("**Steve**: hello there")],
            ),
            (
                "no Hypixel rank",
                "Guild > Alex_99 [Member]: hi",
                vec![guild("**Alex\\_99**: hi")],
            ),
            (
                "no guild rank",
                "Guild > [VIP] Steve: hi",
                vec![guild("**Steve**: hi")],
            ),
            (
                "colon in the message",
                "Guild > [MVP++] Steve [GM]: time: 10:30",
                vec![guild("**Steve**: time: 10:30")],
            ),
            (
                "officer chat",
                "Officer > [VIP] Steve [Officer]: hi",
                vec![officer("**Steve**: hi")],
            ),
            ("guild event", "Guild > Steve joined.", vec![]),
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
            assert_eq!(core.handle(line(text), Instant::now()), expected, "{name}");
        }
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

    // The bridge account went to Limbo one second ago, so the next send goes out at once.
    fn connected_core_with(settings: Settings) -> (Core, Instant) {
        let mut core = Core::new(settings);
        let start = Instant::now();
        core.handle(Event::Connected(Side::Minecraft), start);
        (core, start + Duration::from_secs(1))
    }

    #[test]
    fn bridge_account_goes_to_limbo_on_connect() {
        let mut core = Core::new(settings());
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let steps = [
            (Event::Connected(Side::Minecraft), 0, vec![limbo()]),
            (Event::Connected(Side::Minecraft), 2000, vec![]),
            (Event::Disconnected(Side::Minecraft), 3000, vec![]),
            (Event::Connected(Side::Minecraft), 4000, vec![limbo()]),
        ];
        for (step, (event, ms, expected)) in steps.into_iter().enumerate() {
            assert_eq!(core.handle(event, at(ms)), expected, "step {step}");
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
            ("symbols the game shows", "© ™ ♥ ✔ 1 #", "© ™ ♥ ✔ 1 #"),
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
        let bridge_post = |content: &str| Reply {
            author: DiscordUser {
                display_name: "hybridge".into(),
                username: "hybridge".into(),
                bot: true,
            },
            content: content.into(),
        };
        let cases = [
            (
                "reply to a Discord member",
                Reply {
                    author: user("Bob"),
                    content: "hello".into(),
                },
                "Alice [to] Bob: hi",
            ),
            (
                "target name is cleaned",
                Reply {
                    author: user("[Bob]"),
                    content: "hello".into(),
                },
                "Alice [to] Bob: hi",
            ),
            (
                "reply to a relayed guild chat line",
                bridge_post("**Steve\\_99**: hello"),
                "Alice [to] Steve_99: hi",
            ),
            (
                "reply to another bot",
                bridge_post("Server restart at 10:00"),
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
            (Event::Tick, 1000, vec![gc("Alice: one"), not_waiting(one)]),
            (Event::Tick, 1500, vec![]),
            (Event::Tick, 2100, vec![gc("Alice: two"), not_waiting(two)]),
            (Event::Tick, 5000, vec![]),
            (discord_with_id(3, "three"), 5000, vec![gc("Alice: three")]),
        ];
        for (step, (event, ms, expected)) in steps.into_iter().enumerate() {
            assert_eq!(core.handle(event, at(ms)), expected, "step {step}");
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
            (Event::Tick, 4000, vec![gc("Alice: one"), not_waiting(one)]),
            (Event::Disconnected(Side::Minecraft), 4100, vec![]),
            (discord_with_id(2, "two"), 5000, vec![waiting(two)]),
            (Event::Tick, 6000, vec![]),
        ];
        for (step, (event, ms, expected)) in steps.into_iter().enumerate() {
            assert_eq!(core.handle(event, at(ms)), expected, "step {step}");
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
                vec![],
            ),
            (
                line("Officer > [VIP+] KRISTIAAAAAAAAAN [GM]: Alice: hello"),
                vec![],
            ),
            (
                line("Guild > [MVP+] Steve [Officer]: hello"),
                vec![guild("**Steve**: hello")],
            ),
        ];
        for (step, (event, expected)) in steps.into_iter().enumerate() {
            assert_eq!(core.handle(event, now), expected, "step {step}");
        }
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
            (discord_with_id(1, "one"), 1, vec![gc("Alice: one")]),
            (
                line("Guild > [VIP+] KRISTIAAAAAAAAAN [GM]: Alice: one"),
                1,
                vec![],
            ),
            (line(repeat), 1, vec![]),
            (discord_with_id(2, "two"), 2, vec![gc("Alice: two")]),
            (line(repeat), 2, vec![rejected(two)]),
            (line(repeat), 2, vec![]),
            (Event::Tick, 3, vec![]),
        ];
        for (step, (event, s, expected)) in steps.into_iter().enumerate() {
            assert_eq!(core.handle(event, at(s)), expected, "step {step}");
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
    fn blocked_words_in_a_reply_target_are_censored() {
        let (mut core, now) = connected_core_with(Settings {
            blocked_words: vec!["bad".into()],
            ..settings()
        });
        let event = Event::DiscordMessage(Box::new(DiscordMessage {
            reply_to: Some(Reply {
                author: user("Bad Bob"),
                content: "hey".into(),
            }),
            ..message("hi")
        }));
        assert_eq!(
            core.handle(event, now),
            [censored(1000, "🤐"), gc("Alice [to] censored Bob: hi")]
        );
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
            (Event::Connected(Side::Minecraft), 0, vec![limbo()]),
            (discord_with_id(1, "one"), 1, vec![gc("Alice: one")]),
            (
                line(mute),
                1,
                vec![
                    rejected(one),
                    Action::Alert(format!(
                        "The bridge account is muted, so Discord messages do not reach the game. Hypixel says: {mute}"
                    )),
                    Action::SetAccountState(AccountState::Muted),
                ],
            ),
            (
                line("Guild > [MVP+] Steve [Officer]: still here"),
                1,
                vec![guild("**Steve**: still here")],
            ),
            (discord_with_id(2, "two"), 2, vec![gc("Alice: two")]),
            (line(mute), 2, vec![rejected(two)]),
            (discord_with_id(3, "three"), 3, vec![gc("Alice: three")]),
            (
                line("Guild > [VIP+] KRISTIAAAAAAAAAN [GM]: Alice: three"),
                3,
                vec![
                    Action::Alert("The bridge account can speak again.".into()),
                    Action::SetAccountState(AccountState::Speaking),
                ],
            ),
        ];
        for (step, (event, s, expected)) in steps.into_iter().enumerate() {
            assert_eq!(core.handle(event, at(s)), expected, "step {step}");
        }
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
                Action::Alert(format!(
                    "The bridge account is not in a guild, so Discord messages do not reach the game. Hypixel says: {reply}"
                )),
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
            [guild("🔴 The bridge is offline.")]
        );
        let (mut core, now) = connected_core();
        assert_eq!(core.handle(Event::ShuttingDown, now), []);
    }

    #[test]
    fn readiness_needs_both_connections() {
        let mut core = Core::new(settings());
        let start = Instant::now();
        let steps = [
            (Event::Connected(Side::Minecraft), vec![limbo()]),
            (
                Event::Connected(Side::Discord),
                vec![
                    Action::SetReadiness(true),
                    guild("🟢 The bridge is online."),
                ],
            ),
            (Event::Connected(Side::Discord), vec![]),
            (
                Event::Disconnected(Side::Minecraft),
                vec![
                    Action::SetReadiness(false),
                    guild("🔴 The bridge is offline."),
                ],
            ),
            (Event::Disconnected(Side::Discord), vec![]),
            (Event::Connected(Side::Minecraft), vec![limbo()]),
            (
                Event::Connected(Side::Discord),
                vec![
                    Action::SetReadiness(true),
                    guild("🟢 The bridge is online."),
                ],
            ),
            (
                Event::Disconnected(Side::Discord),
                vec![Action::SetReadiness(false)],
            ),
        ];
        for (step, (event, expected)) in steps.into_iter().enumerate() {
            let now = start + Duration::from_secs(step as u64);
            assert_eq!(core.handle(event, now), expected, "step {step}");
        }
    }
}
