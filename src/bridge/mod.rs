mod chat_line;

use std::collections::VecDeque;
use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use chat_line::{Chat, ChatLine};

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
    DiscordMessage {
        channel: NonZeroU64,
        author: String,
        username: String,
        bot: bool,
        content: String,
    },
}

#[derive(Debug, PartialEq)]
pub enum Action {
    Post {
        channel: NonZeroU64,
        content: String,
    },
    SetReadiness(bool),
    SendInGame(String),
}

// Hypixel publishes no chat rate limit, so this is a cautious guess.
const SEND_INTERVAL: Duration = Duration::from_secs(1);

pub struct Core {
    guild_channel: NonZeroU64,
    officer_channel: Option<NonZeroU64>,
    minecraft_up: bool,
    discord_up: bool,
    bridge_account: Option<String>,
    send_queue: VecDeque<String>,
    last_send: Option<Instant>,
}

impl Core {
    pub fn new(guild_channel: NonZeroU64, officer_channel: Option<NonZeroU64>) -> Self {
        Self {
            guild_channel,
            officer_channel,
            minecraft_up: false,
            discord_up: false,
            bridge_account: None,
            send_queue: VecDeque::new(),
            last_send: None,
        }
    }

    pub fn handle(&mut self, event: Event, now: Instant) -> Vec<Action> {
        let mut actions = self.apply(event);
        actions.extend(self.send_next(now));
        actions
    }

    fn apply(&mut self, event: Event) -> Vec<Action> {
        match event {
            Event::ChatLine(line) => match chat_line::parse(&line) {
                Some(ChatLine::Message { name, .. })
                    if self.bridge_account.as_ref() == Some(&name) =>
                {
                    vec![]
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
            Event::DiscordMessage {
                channel,
                author,
                username,
                bot,
                content,
            } => {
                let chat = [Chat::Guild, Chat::Officer]
                    .into_iter()
                    .find(|&chat| self.relay_channel(chat) == Some(channel));
                let Some(chat) = chat else {
                    return vec![];
                };
                if bot || content.trim().is_empty() {
                    return vec![];
                }
                let command = match chat {
                    Chat::Guild => "gc",
                    Chat::Officer => "oc",
                };
                let message = content.replace("\r\n", " ").replace('\n', " ");
                self.send_queue.push_back(format!(
                    "{command} {}: {message}",
                    in_game_name(&author, &username)
                ));
                vec![]
            }
        }
    }

    fn relay_channel(&self, chat: Chat) -> Option<NonZeroU64> {
        match chat {
            Chat::Guild => Some(self.guild_channel),
            Chat::Officer => self.officer_channel,
        }
    }

    fn send_next(&mut self, now: Instant) -> Option<Action> {
        let waited = self
            .last_send
            .is_none_or(|last| now.duration_since(last) >= SEND_INTERVAL);
        if !self.minecraft_up || !waited {
            return None;
        }
        let command = self.send_queue.pop_front()?;
        self.last_send = Some(now);
        Some(Action::SendInGame(command))
    }

    fn set_connection(&mut self, side: Side, up: bool) -> Vec<Action> {
        let was_ready = self.minecraft_up && self.discord_up;
        if side == Side::Minecraft && up && !self.minecraft_up {
            // Limbo has no lobby chat, so the chat lines are mostly guild chat.
            self.send_queue.push_front("limbo".into());
        }
        match side {
            Side::Minecraft => self.minecraft_up = up,
            Side::Discord => self.discord_up = up,
        }
        let ready = self.minecraft_up && self.discord_up;
        if ready == was_ready {
            vec![]
        } else {
            vec![Action::SetReadiness(ready)]
        }
    }
}

// Bridge mods split a relayed line at these characters to find the author.
fn in_game_name(author: &str, username: &str) -> String {
    let name: String = author
        .chars()
        .filter(|c| !matches!(c, ':' | '»' | '>' | '[' | ']'))
        .collect();
    match name.trim() {
        "" => username.to_string(),
        name => name.to_string(),
    }
}

// Minecraft names may contain "_", which Discord would read as italics.
fn relay_text(name: &str, message: &str) -> String {
    format!("**{}**: {message}", name.replace('_', "\\_"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const GUILD_CHANNEL: NonZeroU64 = NonZeroU64::new(42).unwrap();
    const OFFICER_CHANNEL: NonZeroU64 = NonZeroU64::new(43).unwrap();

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
            let mut core = Core::new(GUILD_CHANNEL, Some(OFFICER_CHANNEL));
            assert_eq!(core.handle(line(text), Instant::now()), expected, "{name}");
        }
    }

    fn discord(author: &str, content: &str) -> Event {
        Event::DiscordMessage {
            channel: GUILD_CHANNEL,
            author: author.into(),
            username: "alice".into(),
            bot: false,
            content: content.into(),
        }
    }

    fn gc(text: &str) -> Action {
        Action::SendInGame(format!("gc {text}"))
    }

    fn limbo() -> Action {
        Action::SendInGame("limbo".into())
    }

    // The bridge account went to Limbo one second ago, so the next send goes out at once.
    fn connected_core() -> (Core, Instant) {
        let mut core = Core::new(GUILD_CHANNEL, Some(OFFICER_CHANNEL));
        let start = Instant::now();
        core.handle(Event::Connected(Side::Minecraft), start);
        (core, start + Duration::from_secs(1))
    }

    #[test]
    fn bridge_account_goes_to_limbo_on_connect() {
        let mut core = Core::new(GUILD_CHANNEL, Some(OFFICER_CHANNEL));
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
    fn officer_relay_channel_goes_to_officer_chat() {
        let (mut core, now) = connected_core();
        let message = Event::DiscordMessage {
            channel: OFFICER_CHANNEL,
            author: "Alice".into(),
            username: "alice".into(),
            bot: false,
            content: "hello officers".into(),
        };
        assert_eq!(
            core.handle(message, now),
            [Action::SendInGame("oc Alice: hello officers".into())]
        );
    }

    #[test]
    fn no_officer_relay_without_an_officer_channel() {
        let mut core = Core::new(GUILD_CHANNEL, None);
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
        let mut core = Core::new(GUILD_CHANNEL, Some(OFFICER_CHANNEL));
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let steps = [
            (Event::Connected(Side::Minecraft), 0, vec![limbo()]),
            (discord("Alice", "one"), 10, vec![]),
            (discord("Alice", "two"), 20, vec![]),
            (Event::Tick, 999, vec![]),
            (Event::Tick, 1000, vec![gc("Alice: one")]),
            (Event::Tick, 1500, vec![]),
            (Event::Tick, 2100, vec![gc("Alice: two")]),
            (Event::Tick, 5000, vec![]),
            (discord("Alice", "three"), 5000, vec![gc("Alice: three")]),
        ];
        for (step, (event, ms, expected)) in steps.into_iter().enumerate() {
            assert_eq!(core.handle(event, at(ms)), expected, "step {step}");
        }
    }

    #[test]
    fn send_queue_waits_for_minecraft() {
        let mut core = Core::new(GUILD_CHANNEL, Some(OFFICER_CHANNEL));
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let steps = [
            (discord("Alice", "one"), 0, vec![]),
            (Event::Tick, 2000, vec![]),
            (Event::Connected(Side::Minecraft), 3000, vec![limbo()]),
            (Event::Tick, 4000, vec![gc("Alice: one")]),
            (Event::Disconnected(Side::Minecraft), 4100, vec![]),
            (discord("Alice", "two"), 5000, vec![]),
            (Event::Tick, 6000, vec![]),
        ];
        for (step, (event, ms, expected)) in steps.into_iter().enumerate() {
            assert_eq!(core.handle(event, at(ms)), expected, "step {step}");
        }
    }

    #[test]
    fn bridge_account_lines_stay_in_the_game() {
        let mut core = Core::new(GUILD_CHANNEL, Some(OFFICER_CHANNEL));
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
                Event::DiscordMessage {
                    channel: GUILD_CHANNEL,
                    author: "hybridge".into(),
                    username: "hybridge".into(),
                    bot: true,
                    content: "**Steve**: hi".into(),
                },
            ),
            (
                "another channel",
                Event::DiscordMessage {
                    channel: other_channel,
                    author: "Alice".into(),
                    username: "alice".into(),
                    bot: false,
                    content: "hi".into(),
                },
            ),
            ("no text, such as an image alone", discord("Alice", "")),
            ("only spaces", discord("Alice", "  ")),
        ];
        for (name, event) in cases {
            let (mut core, now) = connected_core();
            assert_eq!(core.handle(event, now), [], "{name}");
        }
    }

    #[test]
    fn readiness_needs_both_connections() {
        let mut core = Core::new(GUILD_CHANNEL, Some(OFFICER_CHANNEL));
        let start = Instant::now();
        let steps = [
            (Event::Connected(Side::Minecraft), vec![limbo()]),
            (
                Event::Connected(Side::Discord),
                vec![Action::SetReadiness(true)],
            ),
            (Event::Connected(Side::Discord), vec![]),
            (
                Event::Disconnected(Side::Minecraft),
                vec![Action::SetReadiness(false)],
            ),
            (Event::Disconnected(Side::Discord), vec![]),
            (Event::Connected(Side::Minecraft), vec![limbo()]),
        ];
        for (step, (event, expected)) in steps.into_iter().enumerate() {
            let now = start + Duration::from_secs(step as u64);
            assert_eq!(core.handle(event, now), expected, "step {step}");
        }
    }
}
