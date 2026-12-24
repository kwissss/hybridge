use std::collections::VecDeque;
use std::time::{Duration, Instant};

use super::chat_authors::Author;
use super::chat_look::{LineAuthor, NameColors};
use super::in_game::GameLine;
use super::late_answers::{LateAnswers, UnansweredLine};
use super::links;
use super::lost_messages::Origin;
use super::runner::Retry;
use super::{
    Action, Chat, Core, LinkEncoder, LostReason, Mark, MessageRef, NO_RANK_COLOR, ONLINE_LINE,
    ReactionEmoji, Rejection, RelayLine, SEND_INTERVAL, SentLine,
};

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
    text: GameLine,
    origin: Option<Origin>,
    last_part: bool,
    // A command reply, which Hypixel can call a repeat of the last one, such as a second
    // !online in a row. It goes again once, with a mark at its end.
    reply: bool,
    // The time of the event that first queued the line, which a second try keeps.
    written: Option<Instant>,
    // Hypixel refused it for speed once, so a second refusal fails it.
    retried: bool,
}

impl Line {
    fn late(&self, now: Instant) -> bool {
        self.written
            .is_some_and(|written| now.duration_since(written) >= LINE_AGE_LIMIT)
    }
}

// The last send, which an echo or a rejection belongs to. After a chat line, the next line
// waits for one of them, so that the answer cannot land on the next line.
struct InFlight {
    line: Line,
    sent: Instant,
    answer_due: Option<Instant>,
}

pub(super) struct Sent {
    id: LineId,
    pub(super) kind: &'static str,
    pub(super) line: GameLine,
    // An online line on its first try, whose text the core sets now. A second try keeps it.
    new_probe: bool,
    pub(super) written: Option<Instant>,
}

pub(super) struct Rejected {
    pub(super) actions: Vec<Action>,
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
    late_answers: LateAnswers,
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

    fn line(&mut self, kind: &'static str, sort: Sort, text: GameLine) -> Line {
        Line {
            id: self.new_id(),
            kind,
            sort,
            text,
            origin: None,
            last_part: true,
            reply: false,
            written: self.event,
            retried: false,
        }
    }

    fn push_back(&mut self, line: Line) -> LineId {
        let id = line.id;
        self.lines.push_back(line);
        id
    }

    pub(super) fn push(&mut self, kind: &'static str, line: GameLine) -> LineId {
        let line = self.line(kind, Sort::Other, line);
        self.push_back(line)
    }

    // Hypixel answers a raw line of guild chat or officer chat as it answers each other one.
    pub(super) fn push_raw(&mut self, line: GameLine) -> LineId {
        let text = line.sent();
        let first = text.split(' ').next().unwrap_or_default();
        let sort = if [Chat::Guild, Chat::Officer]
            .map(Chat::chat_prefix)
            .contains(&first)
        {
            Sort::Chat
        } else {
            Sort::Other
        };
        let line = self.line("raw", sort, line);
        self.push_back(line)
    }

    pub(super) fn push_chat(&mut self, chat: Chat, line: GameLine) {
        let line = self.line(chat.chat_prefix(), Sort::Chat, line);
        self.push_back(line);
    }

    // A fixed line, such as `limbo`, is its own kind.
    pub(super) fn push_fixed(&mut self, line: &'static str) {
        self.push(line, GameLine::fixed(line));
    }

    pub(super) fn push_reply(&mut self, chat: Chat, line: GameLine) {
        let line = Line {
            reply: true,
            ..self.line(chat.chat_prefix(), Sort::Chat, line)
        };
        self.push_back(line);
    }

    pub(super) fn push_message(&mut self, message: MessageRef, chat: Chat, parts: Vec<GameLine>) {
        let count = parts.len();
        for (index, text) in parts.into_iter().enumerate() {
            let line = Line {
                origin: Some(Origin { message, chat }),
                last_part: index + 1 == count,
                ..self.line(chat.chat_prefix(), Sort::Chat, text)
            };
            self.push_back(line);
        }
    }

    // Ahead of everything that waits.
    fn push_front(&mut self, line: Line) -> LineId {
        let id = line.id;
        self.lines.push_front(line);
        id
    }

    pub(super) fn push_first(&mut self, kind: &'static str, line: GameLine) -> LineId {
        let line = self.line(kind, Sort::Other, line);
        self.push_front(line)
    }

    fn probe(&mut self) -> Line {
        let text = GameLine::fixed(ONLINE_LINE);
        self.line(Chat::Guild.chat_prefix(), Sort::Probe, text)
    }

    pub(super) fn push_probe(&mut self) {
        let line = self.probe();
        self.push_back(line);
    }

    pub(super) fn push_probe_first(&mut self) {
        let line = self.probe();
        self.push_front(line);
    }

    pub(super) fn push_fixed_first(&mut self, line: &'static str) {
        self.push_first(line, GameLine::fixed(line));
    }

    // No chat line waits ahead of the probe.
    pub(super) fn probe_waits_first(&self) -> bool {
        (self.lines.iter())
            .find(|line| line.sort != Sort::Other)
            .is_some_and(|line| line.sort == Sort::Probe)
    }

    pub(super) fn probe_waits_last(&self) -> bool {
        (self.lines.back()).is_some_and(|line| line.sort == Sort::Probe)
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
        let Some(InFlight { line, sent, .. }) = self
            .in_flight
            .take_if(|sent| sent.answer_due.is_some_and(|due| now >= due))
        else {
            return Vec::new();
        };
        self.late_answers.remember(UnansweredLine {
            text: line.text,
            origin: line.origin,
            last_part: line.last_part,
            error,
            sent,
            given_up: now,
        });
        self.lose_message(line.origin, LostReason::NoAnswer, error)
    }

    // Hypixel answers no line of a lost connection.
    pub(super) fn connection_lost(&mut self, error: ReactionEmoji) -> Vec<Action> {
        self.late_answers.clear();
        let Some(in_flight) = self.in_flight.take_if(|sent| sent.answer_due.is_some()) else {
            return Vec::new();
        };
        self.lose_message(in_flight.line.origin, LostReason::Disconnected, error)
    }

    pub(super) fn late(&self, now: Instant) -> Vec<LineId> {
        let late = self.lines.iter().filter(|line| line.late(now));
        late.map(|line| line.id).collect()
    }

    // The parts of a message were queued together, so they are late together.
    pub(super) fn drop_late_chat(&mut self, now: Instant, error: ReactionEmoji) -> Vec<Action> {
        let (late, kept): (VecDeque<Line>, _) = std::mem::take(&mut self.lines)
            .into_iter()
            .partition(|line| line.sort == Sort::Chat && line.late(now));
        self.lines = kept;
        self.unsent(late, LostReason::TooOld, error)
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
        let sent = Sent {
            id: line.id,
            kind: line.kind,
            line: line.text.clone(),
            new_probe: line.sort == Sort::Probe && !line.retried,
            written: line.written,
        };
        self.in_flight = Some(InFlight {
            line,
            sent: now,
            answer_due,
        });
        Some(sent)
    }

    fn set_text_in_flight(&mut self, text: GameLine) {
        if let Some(sent) = &mut self.in_flight {
            sent.line.text = text;
        }
    }

    fn sent_after(&self, at: Instant) -> bool {
        self.last_send.is_some_and(|last| last > at)
    }

    // The line in flight goes again first, once, and a second refusal fails it.
    fn line_refused_for_speed(&mut self, error: ReactionEmoji) -> Vec<Action> {
        let Some(InFlight { mut line, .. }) = self.in_flight.take() else {
            return Vec::new();
        };
        if line.retried {
            return self.lose_message(line.origin, LostReason::TooFast, error);
        }
        line.retried = true;
        self.lines.push_front(line);
        Vec::new()
    }

    // The runner keeps a guild command's line, which goes again first.
    fn retry_command(&mut self, id: LineId, retry: Retry) {
        self.forget(id);
        let line = Line {
            id,
            written: retry.written,
            retried: true,
            ..self.line(retry.kind, Sort::Other, retry.line)
        };
        self.push_front(line);
    }

    // The line of a guild command in flight is the runner's, which reads Hypixel's answer.
    fn forget(&mut self, id: LineId) {
        self.in_flight.take_if(|sent| sent.line.id == id);
    }

    // The bridge account's own line came back from the game. The chat of a relayed message
    // comes back with its last part only, so the message counts once.
    pub(super) fn delivered(&mut self, chat: Chat, text: &str, now: Instant) -> Vec<Action> {
        let shown = format!("{} {text}", chat.chat_prefix());
        let of_line_in_flight =
            (self.in_flight.as_ref()).is_some_and(|sent| sent.line.text.sent() == shown);
        if !of_line_in_flight && let Some(actions) = self.late_answers.answered(&shown, now) {
            return actions;
        }
        // Hypixel can change a text, so a line that matches none is the answer to the line in
        // flight.
        let Some(InFlight { line, .. }) = self.in_flight.take() else {
            return Vec::new();
        };
        (line.origin.into_iter())
            .filter(|_| line.last_part)
            .map(|origin| Action::RelayedToGame(origin.chat))
            .collect()
    }

    // The rest of a rejected message is dropped, and a repeated reply goes again once.
    pub(super) fn rejected(&mut self, repeat: bool, error: ReactionEmoji) -> Rejected {
        let Some(InFlight { line, .. }) = self.in_flight.take() else {
            return Rejected {
                actions: Vec::new(),
            };
        };
        if line.reply && repeat {
            self.repeat_marks += 1;
            let marked = line.text.with_mark(&format!(" - {}", self.repeat_marks));
            let repeat = Line {
                written: line.written,
                ..self.line(line.kind, line.sort, marked)
            };
            self.push_front(repeat);
        }
        let reason = if repeat {
            LostReason::Repeat
        } else {
            LostReason::Refused
        };
        Rejected {
            actions: self.lose_message(line.origin, reason, error),
        }
    }

    // The rest of a failed message never goes.
    fn lose_message(
        &mut self,
        origin: Option<Origin>,
        reason: LostReason,
        error: ReactionEmoji,
    ) -> Vec<Action> {
        let Some(origin) = origin else {
            return Vec::new();
        };
        self.lines.retain(|line| line.origin != Some(origin));
        origin.lost(reason, error).into()
    }

    // Queued messages never reach the game, so their senders learn it. A message whose last line is
    // on its way does not count as lost, because nobody knows whether it arrives.
    pub(super) fn drop_all(&mut self, error: ReactionEmoji) -> Vec<Action> {
        let queued = std::mem::take(&mut self.lines);
        self.unsent(queued, LostReason::Stopping, error)
    }

    pub(super) fn remove(&mut self, id: LineId) {
        self.lines.retain(|line| line.id != id);
    }

    // A message in parts is lost once.
    fn unsent(
        &mut self,
        lines: VecDeque<Line>,
        reason: LostReason,
        error: ReactionEmoji,
    ) -> Vec<Action> {
        let mut origins: Vec<Origin> = Vec::new();
        for origin in lines.into_iter().filter_map(|line| line.origin) {
            if !origins.contains(&origin) {
                origins.push(origin);
            }
        }
        // An earlier part can still wait for its answer, which must not lose the message again.
        if let Some(sent) = &mut self.in_flight {
            sent.line.origin.take_if(|origin| origins.contains(origin));
        }
        (origins.into_iter())
            .flat_map(|origin| origin.lost(reason, error))
            .collect()
    }
}

impl Core {
    // The slash reply already shows the answer on Discord, so it goes to the game only.
    pub(super) fn answer_in_game(&mut self, chat: Option<Chat>, text: String) {
        if let Some(chat) = chat {
            let line = GameLine::chat(chat, &text, self.settings.filtered_words());
            self.send_queue.push_reply(chat, line);
        }
    }

    // The line of an answer, where outside text gets its links encoded, or their placeholders when
    // the encoded links do not fit.
    pub(super) fn answer_game_line(&self, chat: Chat, text: &str, outside: bool) -> GameLine {
        let filtered = self.settings.filtered_words();
        let (words, found) = links::extract(text, &[]);
        if !outside || found.is_empty() {
            return GameLine::chat(chat, text, filtered);
        }
        let with_links = |encoder| {
            let encoded = found.iter().map(|link| links::encode(link, encoder));
            let words: Vec<String> = std::iter::once(words.clone()).chain(encoded).collect();
            words.join(" ")
        };
        let mut line = with_links(self.settings.link_encoder());
        if GameLine::chat_text_length(&line, filtered) > GameLine::room(chat.chat_prefix()) {
            line = with_links(LinkEncoder::Placeholder);
        }
        GameLine::chat(chat, &line, filtered)
    }

    // The echo of the reply never reaches Discord, so the core posts it there itself.
    // A reply can repeat a member's words, so it passes the filtered words too.
    pub(super) fn reply_in_game(
        &mut self,
        chat: Chat,
        text: String,
        outside: bool,
        now: Instant,
    ) -> Vec<Action> {
        // The bridge channel shows the answer as the game got it, but a link stays a link there.
        let shown = GameLine::chat(chat, &text, self.settings.filtered_words())
            .text_after(chat.chat_prefix())
            .to_string();
        let line = self.answer_game_line(chat, &text, outside);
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
            text: shown,
            outside,
        };
        self.post_line(channel, line, None, now)
    }

    // Hypixel answers in order, so the refusal belongs to the oldest guild command that waits for
    // its answer, or else to the last line. A command that went out longer than the answer wait
    // ago got its answer, read or not, so a refusal after a later line is not its.
    pub(super) fn refused_for_speed(&mut self, rejection: Rejection, now: Instant) -> Vec<Action> {
        let command = (self.runner.went_out())
            .find(|&(_, sent)| now < sent + ANSWER_WAIT || !self.send_queue.sent_after(sent))
            .map(|(command, _)| command);
        let Some(command) = command else {
            let error = self.mark_reaction(Mark::Error);
            return self.send_queue.line_refused_for_speed(error);
        };
        match self.runner.retry(command) {
            Some(retry) => {
                self.send_queue.retry_command(command, retry);
                Vec::new()
            }
            None => {
                self.send_queue.forget(command);
                self.in_flight_refused_twice(command, rejection, now)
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
        let Some(mut sent) = self.send_queue.next(now) else {
            return actions;
        };
        let mut version_save = None;
        if sent.new_probe {
            (sent.line, version_save) = self.online_line_sent();
            self.send_queue.set_text_in_flight(sent.line.clone());
        }
        // The runner knows its line by the text, which a raw line can share.
        if !self.raw_lines.sent(sent.id, now) {
            self.runner.sent(&sent.line, sent.written, now);
        }
        self.trace.sent = Some(SentLine {
            kind: sent.kind,
            // Only when an earlier event queued the line.
            queued: sent.written.filter(|&written| written != now),
        });
        actions.push(Action::SendInGame(sent.line.sent()));
        actions.extend(version_save);
        actions
    }
}
