use std::collections::{HashSet, VecDeque};
use std::time::{Duration, Instant};

use super::chat_authors::Author;
use super::chat_line::ClassifiedLine;
use super::chat_look::{LineAuthor, NameColors};
use super::runner::Retry;
use super::{
    Action, Chat, Core, Mark, MessageRef, NO_RANK_COLOR, ReactionEmoji, RelayLine, SEND_INTERVAL,
    SentLine, in_game,
};

const WAITING: &str = "⏳";

// Hypixel can take more than SEND_INTERVAL to answer a chat line, and it drops some lines with no
// answer at all.
const ANSWER_WAIT: Duration = Duration::from_secs(3);

// Guild chat is instant messaging, so a chat line or a guild command that someone waits for
// never goes after this long in the queue.
const LINE_AGE_LIMIT: Duration = Duration::from_secs(15);

// What Hypixel answers a line with.
#[derive(Clone, Copy, PartialEq)]
enum Sort {
    // A line in guild chat or officer chat, which Hypixel shows back or rejects.
    Chat,
    // The online line, which shows whether the account can speak. No person waits for it, so
    // it waits for the connection however long it takes.
    Probe,
    // A guild command, whose answer the runner reads, or another line, such as `limbo`.
    Other,
}

struct Line {
    id: LineId,
    // What the line is, for the trace of its send, such as `gc` or `g kick`.
    kind: &'static str,
    sort: Sort,
    text: String,
    origin: Option<MessageRef>,
    last_part: bool,
    // A command reply, which Hypixel can call a repeat of the last one, such as a second
    // !online in a row. It goes again once, with a mark at its end.
    reply: bool,
    // The chat of a relayed message, on its last part only, so the message counts once.
    relayed: Option<Chat>,
    // The time of the event that first queued the line, which a second try keeps.
    queued: Option<Instant>,
    // Hypixel refused it as too fast once, so a second refusal fails it.
    retried: bool,
}

impl Line {
    fn late(&self, now: Instant) -> bool {
        self.queued
            .is_some_and(|queued| now.duration_since(queued) >= LINE_AGE_LIMIT)
    }
}

// The last send, which an echo or a rejection belongs to. After a chat line, the next line
// waits for one of them, so that the answer cannot land on the next line.
struct InFlight {
    line: Line,
    answer_due: Option<Instant>,
}

pub(super) struct Sent {
    pub(super) kind: &'static str,
    pub(super) line: String,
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

    fn line(&mut self, kind: &'static str, sort: Sort, text: String) -> Line {
        Line {
            id: self.new_id(),
            kind,
            sort,
            text,
            origin: None,
            last_part: true,
            reply: false,
            relayed: None,
            queued: self.event,
            retried: false,
        }
    }

    fn push_back(&mut self, line: Line) -> LineId {
        let id = line.id;
        self.lines.push_back(line);
        id
    }

    pub(super) fn push(&mut self, kind: &'static str, line: impl Into<String>) -> LineId {
        let line = self.line(kind, Sort::Other, line.into());
        self.push_back(line)
    }

    pub(super) fn push_chat(&mut self, chat: Chat, line: String) {
        let line = self.line(chat.chat_prefix(), Sort::Chat, line);
        self.push_back(line);
    }

    // A fixed line, such as `limbo`, is its own kind.
    pub(super) fn push_fixed(&mut self, line: &'static str) {
        self.push(line, line);
    }

    pub(super) fn push_reply(&mut self, chat: Chat, line: String) {
        let line = Line {
            reply: true,
            ..self.line(chat.chat_prefix(), Sort::Chat, line)
        };
        self.push_back(line);
    }

    pub(super) fn push_message(&mut self, origin: MessageRef, chat: Chat, parts: Vec<String>) {
        let count = parts.len();
        for (index, text) in parts.into_iter().enumerate() {
            let last_part = index + 1 == count;
            let line = Line {
                origin: Some(origin),
                last_part,
                relayed: last_part.then_some(chat),
                ..self.line(chat.chat_prefix(), Sort::Chat, text)
            };
            self.lines.push_back(line);
        }
        self.just_queued = Some(origin);
    }

    // Ahead of everything that waits.
    fn push_front(&mut self, line: Line) -> LineId {
        let id = line.id;
        self.lines.push_front(line);
        id
    }

    pub(super) fn push_first(&mut self, kind: &'static str, text: &str) -> LineId {
        let line = self.line(kind, Sort::Other, text.into());
        self.push_front(line)
    }

    pub(super) fn push_probe(&mut self, text: &str) {
        let line = self.line(Chat::Guild.chat_prefix(), Sort::Probe, text.into());
        self.push_back(line);
    }

    pub(super) fn push_probe_first(&mut self, text: &str) {
        let line = self.line(Chat::Guild.chat_prefix(), Sort::Probe, text.into());
        self.push_front(line);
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

    // A chat line that Hypixel did not answer in time failed like a rejected one.
    pub(super) fn unanswered(&mut self, now: Instant, error: ReactionEmoji) -> Vec<Action> {
        let Some(in_flight) = self
            .in_flight
            .take_if(|sent| sent.answer_due.is_some_and(|due| now >= due))
        else {
            return Vec::new();
        };
        self.drop_message(in_flight.line.origin, error)
    }

    // Hypixel answers no line of a lost connection.
    pub(super) fn connection_lost(&mut self, error: ReactionEmoji) -> Vec<Action> {
        let Some(in_flight) = self.in_flight.take_if(|sent| sent.answer_due.is_some()) else {
            return Vec::new();
        };
        self.drop_message(in_flight.line.origin, error)
    }

    pub(super) fn late(&self, now: Instant) -> Vec<LineId> {
        let late = self.lines.iter().filter(|line| line.late(now));
        late.map(|line| line.id).collect()
    }

    // The parts of a message were queued together, so they are late together.
    pub(super) fn drop_late_chat(&mut self, now: Instant, error: ReactionEmoji) -> Vec<Action> {
        let mut unsent: Vec<MessageRef> = Vec::new();
        self.lines.retain(|line| {
            let late = line.sort == Sort::Chat && line.late(now);
            if late
                && let Some(origin) = line.origin
                && !unsent.contains(&origin)
            {
                unsent.push(origin);
            }
            !late
        });
        unsent
            .into_iter()
            .flat_map(|origin| self.reject(origin, error))
            .collect()
    }

    pub(super) fn next(&mut self, now: Instant) -> Option<Sent> {
        if self
            .last_send
            .is_some_and(|last| now.duration_since(last) < SEND_INTERVAL)
            || self
                .in_flight
                .as_ref()
                .is_some_and(|sent| sent.answer_due.is_some())
        {
            return None;
        }
        let line = self.lines.pop_front()?;
        self.last_send = Some(now);
        // Hypixel shows only a chat line back. The runner waits for the answer of a guild command.
        let answer_due = matches!(line.sort, Sort::Chat | Sort::Probe).then_some(now + ANSWER_WAIT);
        let text = line.text.clone();
        let mut reactions = Vec::new();
        if let Some(origin) = line.origin
            && line.last_part
            && self.waiting.remove(&origin)
        {
            reactions.push(origin.unreact(WAITING));
        }
        let sent = Sent {
            kind: line.kind,
            line: text,
            queued: line.queued,
            reactions,
        };
        self.in_flight = Some(InFlight { line, answer_due });
        Some(sent)
    }

    // The line in flight goes again first, once.
    fn too_fast(&mut self) -> bool {
        let Some(InFlight { mut line, .. }) = self.in_flight.take_if(|sent| !sent.line.retried)
        else {
            return false;
        };
        line.retried = true;
        self.lines.push_front(line);
        true
    }

    // The runner keeps a guild command's line, which goes again first.
    fn retry_command(&mut self, id: LineId, retry: Retry) {
        self.forget(id);
        self.lines.push_front(Line {
            id,
            kind: retry.kind,
            sort: Sort::Other,
            text: retry.line,
            origin: None,
            last_part: true,
            reply: false,
            relayed: None,
            queued: retry.written,
            retried: true,
        });
    }

    // The line of a guild command in flight is the runner's, which reads Hypixel's answer.
    fn forget(&mut self, id: LineId) {
        self.in_flight.take_if(|sent| sent.line.id == id);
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
        self.in_flight.take().and_then(|sent| sent.line.relayed)
    }

    // The rest of a rejected message is dropped, and a repeated reply goes again once.
    pub(super) fn rejected(&mut self, repeat: bool, error: ReactionEmoji) -> Rejected {
        let Some(InFlight { line, .. }) = self.in_flight.take() else {
            return Rejected {
                reactions: Vec::new(),
            };
        };
        if line.reply && repeat {
            self.repeat_marks += 1;
            let marked = in_game::with_mark(&line.text, &format!(" - {}", self.repeat_marks));
            let repeat = Line {
                queued: line.queued,
                ..self.line(line.kind, line.sort, marked)
            };
            self.push_front(repeat);
        }
        Rejected {
            reactions: self.drop_message(line.origin, error),
        }
    }

    // The rest of a failed message never goes.
    fn drop_message(&mut self, origin: Option<MessageRef>, error: ReactionEmoji) -> Vec<Action> {
        let Some(origin) = origin else {
            return Vec::new();
        };
        self.lines.retain(|line| line.origin != Some(origin));
        self.reject(origin, error)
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
            self.send_queue
                .push_reply(chat, in_game::fit_line(chat.chat_prefix(), &text));
        }
    }

    // The echo of the reply never reaches Discord, so the core posts it there itself.
    // A reply can repeat a member's words, so it passes the filtered words too.
    pub(super) fn reply_in_game(&mut self, chat: Chat, text: String, now: Instant) -> Vec<Action> {
        let (text, _) = in_game::censor(&text, self.settings.filtered_words());
        let line = in_game::fit_line(chat.chat_prefix(), &in_game::hypixel_safe(&text));
        // The bridge channel shows the answer as the game got it.
        let text = line[chat.chat_prefix().len() + 1..].to_string();
        self.send_queue.push_reply(chat, line);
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

    // Hypixel answers in order, so the refusal belongs to the oldest guild command that waits for
    // its answer, or else to the last line. None when it fails the last line as a rejection.
    pub(super) fn too_fast(&mut self, line: &ClassifiedLine, now: Instant) -> Option<Vec<Action>> {
        let Some(command) = self.runner.oldest_sent() else {
            return self.send_queue.too_fast().then(Vec::new);
        };
        match self.runner.retry(command) {
            Some(retry) => {
                self.send_queue.retry_command(command, retry);
                Some(Vec::new())
            }
            None => {
                self.send_queue.forget(command);
                Some(self.in_flight_too_fast(line, now).unwrap_or_default())
            }
        }
    }

    pub(super) fn send_next(&mut self, now: Instant) -> Vec<Action> {
        let error = self.mark_reaction(Mark::Error);
        let mut actions = self.send_queue.unanswered(now, error);
        actions.extend(self.in_flight_late(now));
        actions.extend(self.send_queue.drop_late_chat(now, error));
        if !self.connections.minecraft() {
            return actions;
        }
        let Some(sent) = self.send_queue.next(now) else {
            return actions;
        };
        self.runner.sent(&sent.line, sent.queued, now);
        self.trace.sent = Some(SentLine {
            kind: sent.kind,
            // Only when an earlier event queued the line.
            queued: sent.queued.filter(|&queued| queued != now),
        });
        actions.push(Action::SendInGame(in_game::game_safe(&sent.line)));
        actions.extend(sent.reactions);
        actions
    }
}
