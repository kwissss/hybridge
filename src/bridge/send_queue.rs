use std::collections::{HashSet, VecDeque};
use std::time::Instant;

use super::chat_authors::Author;
use super::chat_look::{LineAuthor, NameColors};
use super::{
    Action, Chat, Core, MessageRef, NO_RANK_COLOR, ReactionEmoji, RelayLine, SEND_INTERVAL,
    SentLine, in_game,
};

const WAITING: &str = "⏳";

struct Line {
    id: LineId,
    // What the line is, for the trace of its send, such as `gc` or `g kick`.
    kind: &'static str,
    text: String,
    origin: Option<MessageRef>,
    last_part: bool,
    // A command reply, which Hypixel can call a repeat of the last one, such as a second
    // !online in a row. It goes again once, with a mark at its end.
    reply: bool,
    // The chat of a relayed message, on its last part only, so the message counts once.
    relayed: Option<Chat>,
    // The time of the event that queued the line.
    queued: Option<Instant>,
}

// The last send. Hypixel answers a send at once, so a rejection belongs to it.
struct InFlight {
    origin: Option<MessageRef>,
    reply: Option<(&'static str, String)>,
    relayed: Option<Chat>,
}

pub(super) struct Sent {
    pub(super) kind: &'static str,
    pub(super) line: String,
    // Only when an earlier event queued the line.
    pub(super) queued: Option<Instant>,
    // The ⏳ goes away with the last part of a message.
    pub(super) reactions: Vec<Action>,
}

pub(super) struct Rejected {
    pub(super) reactions: Vec<Action>,
}

// One queued line, which another line with the same text is not.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct LineId(u64);

// Lines for the game, one per SEND_INTERVAL, with the Discord messages that wait for them.
#[derive(Default)]
pub(super) struct SendQueue {
    lines: VecDeque<Line>,
    last_send: Option<Instant>,
    in_flight: Option<InFlight>,
    waiting: HashSet<MessageRef>,
    just_queued: Option<MessageRef>,
    // Each repeated reply gets a new mark, so the next one is no repeat either.
    repeat_marks: u32,
    // The time of the event that the core handles, which names that event.
    event: Option<Instant>,
    next_id: u64,
}

impl SendQueue {
    pub(super) fn event(&mut self, now: Instant) {
        self.event = Some(now);
    }

    fn new_id(&mut self) -> LineId {
        self.next_id += 1;
        LineId(self.next_id)
    }

    fn push_line(
        &mut self,
        kind: &'static str,
        text: String,
        origin: Option<MessageRef>,
        last_part: bool,
        reply: bool,
    ) -> LineId {
        let id = self.new_id();
        self.lines.push_back(Line {
            id,
            kind,
            text,
            origin,
            last_part,
            reply,
            relayed: None,
            queued: self.event,
        });
        id
    }

    pub(super) fn push(&mut self, kind: &'static str, line: impl Into<String>) -> LineId {
        self.push_line(kind, line.into(), None, true, false)
    }

    // A fixed line, such as `limbo`, is its own kind.
    pub(super) fn push_fixed(&mut self, line: &'static str) {
        self.push(line, line);
    }

    pub(super) fn push_reply(&mut self, kind: &'static str, line: String) {
        self.push_line(kind, line, None, true, true);
    }

    pub(super) fn push_message(&mut self, origin: MessageRef, chat: Chat, parts: Vec<String>) {
        let count = parts.len();
        for (index, text) in parts.into_iter().enumerate() {
            let last_part = index + 1 == count;
            let id = self.new_id();
            self.lines.push_back(Line {
                id,
                kind: chat.chat_prefix(),
                text,
                origin: Some(origin),
                last_part,
                reply: false,
                relayed: last_part.then_some(chat),
                queued: self.event,
            });
        }
        self.just_queued = Some(origin);
    }

    // Ahead of everything that waits.
    pub(super) fn push_first(&mut self, kind: &'static str, text: &str) -> LineId {
        let id = self.new_id();
        self.lines.push_front(Line {
            id,
            kind,
            text: text.into(),
            origin: None,
            last_part: true,
            reply: false,
            relayed: None,
            queued: self.event,
        });
        id
    }

    pub(super) fn push_fixed_first(&mut self, line: &'static str) {
        self.push_first(line, line);
    }

    pub(super) fn first(&self) -> Option<&str> {
        self.lines.front().map(|line| line.text.as_str())
    }

    pub(super) fn last(&self) -> Option<&str> {
        self.lines.back().map(|line| line.text.as_str())
    }

    // A message in parts counts once.
    pub(super) fn messages(&self) -> usize {
        self.lines
            .iter()
            .filter(|line| line.origin.is_some() && line.last_part)
            .count()
    }

    pub(super) fn next(&mut self, now: Instant) -> Option<Sent> {
        if self
            .last_send
            .is_some_and(|last| now.duration_since(last) < SEND_INTERVAL)
        {
            return None;
        }
        let line = self.lines.pop_front()?;
        self.last_send = Some(now);
        self.in_flight = Some(InFlight {
            origin: line.origin,
            reply: line.reply.then(|| (line.kind, line.text.clone())),
            relayed: line.relayed,
        });
        let mut reactions = Vec::new();
        if let Some(origin) = line.origin
            && line.last_part
            && self.waiting.remove(&origin)
        {
            reactions.push(origin.unreact(WAITING));
        }
        Some(Sent {
            kind: line.kind,
            line: line.text,
            queued: line.queued.filter(|&queued| queued != now),
            reactions,
        })
    }

    // A message that is still queued after a send waits visibly.
    pub(super) fn waiting(&mut self) -> Option<Action> {
        let origin = self.just_queued.take()?;
        if !self.lines.iter().any(|line| line.origin == Some(origin)) {
            return None;
        }
        self.waiting.insert(origin);
        Some(origin.react(ReactionEmoji::Unicode(WAITING)))
    }

    // The bridge account's own line came back from the game. The chat of a relayed message
    // comes back with its last part.
    pub(super) fn delivered(&mut self) -> Option<Chat> {
        self.in_flight.take().and_then(|sent| sent.relayed)
    }

    // The rest of a rejected message is dropped, and a repeated reply goes again once.
    pub(super) fn rejected(&mut self, repeat: bool, error: ReactionEmoji) -> Rejected {
        let Some(sent) = self.in_flight.take() else {
            return Rejected {
                reactions: Vec::new(),
            };
        };
        if let Some((kind, reply)) = sent.reply
            && repeat
        {
            self.repeat_marks += 1;
            let marked = in_game::with_mark(&reply, &format!(" - {}", self.repeat_marks));
            self.push_first(kind, &marked);
        }
        let mut reactions = Vec::new();
        if let Some(origin) = sent.origin {
            self.lines.retain(|line| line.origin != Some(origin));
            reactions.extend(self.reject(origin, error));
        }
        Rejected { reactions }
    }

    // Queued messages never reach the game, so their senders learn it.
    pub(super) fn drop_all(&mut self, error: ReactionEmoji) -> Vec<Action> {
        let mut unsent: Vec<MessageRef> = Vec::new();
        for origin in self.lines.drain(..).filter_map(|line| line.origin) {
            if !unsent.contains(&origin) {
                unsent.push(origin);
            }
        }
        unsent
            .into_iter()
            .flat_map(|origin| self.reject(origin, error))
            .collect()
    }

    pub(super) fn remove(&mut self, id: LineId) {
        self.lines.retain(|line| line.id != id);
    }

    fn reject(&mut self, origin: MessageRef, error: ReactionEmoji) -> Vec<Action> {
        let mut reactions = vec![origin.react(error)];
        if self.waiting.remove(&origin) {
            reactions.push(origin.unreact(WAITING));
        }
        reactions
    }
}

impl Core {
    // The slash reply already shows the answer on Discord, so it goes to the game only.
    pub(super) fn answer_in_game(&mut self, chat: Option<Chat>, text: String) {
        if let Some(chat) = chat {
            let (text, _) = in_game::censor(&text, self.settings.filtered_words());
            let text = in_game::hypixel_safe(&text);
            self.send_queue.push_reply(
                chat.chat_prefix(),
                in_game::fit_line(chat.chat_prefix(), &text),
            );
        }
    }

    // The echo of the reply never reaches Discord, so the core posts it there itself.
    // A reply can repeat a member's words, so it passes the filtered words too.
    pub(super) fn reply_in_game(&mut self, chat: Chat, text: String, now: Instant) -> Vec<Action> {
        let (text, _) = in_game::censor(&text, self.settings.filtered_words());
        let line = in_game::fit_line(chat.chat_prefix(), &in_game::hypixel_safe(&text));
        // The bridge channel shows the answer as the game got it.
        let text = line[chat.chat_prefix().len() + 1..].to_string();
        self.send_queue.push_reply(chat.chat_prefix(), line);
        let Some(channel) = self.bridge_channel(chat) else {
            return vec![];
        };
        let account = self
            .bridge_account
            .name()
            .map(|name| name.plain().to_string())
            .unwrap_or_default();
        let lookup = self
            .bridge_account
            .uuid()
            .map_or(Author::Unknown, Author::Found);
        let line = RelayLine {
            author: Box::new(LineAuthor {
                name: account,
                rank: None,
                tag: None,
                colors: NameColors {
                    rank: NO_RANK_COLOR,
                    plus: None,
                    tag: None,
                },
                lookup,
            }),
            text,
        };
        self.post_line(channel, line, None, now)
    }

    pub(super) fn send_next(&mut self, now: Instant) -> Vec<Action> {
        if !self.connections.minecraft() {
            return vec![];
        }
        let Some(sent) = self.send_queue.next(now) else {
            return vec![];
        };
        self.runner.sent(&sent.line, now);
        self.trace.sent = Some(SentLine {
            kind: sent.kind,
            queued: sent.queued,
        });
        let mut actions = vec![Action::SendInGame(in_game::game_safe(&sent.line))];
        actions.extend(sent.reactions);
        actions
    }
}
