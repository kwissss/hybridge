use std::collections::VecDeque;
use std::time::{Duration, Instant};

use super::chat_line::ClassifiedLine;
use super::game_answers::AnswerPost;
use super::in_game::GameLine;
use super::late_answers::{LateAnswers, UnansweredLine};
use super::lost_messages::{LostReplies, Origin};
use super::runner::Retry;
use super::{
    Action, Chat, Core, LostReason, Mark, ONLINE_LINE, ReactionEmoji, Rejection, SEND_INTERVAL,
    SentLine,
};

// Hypixel can take more than SEND_INTERVAL to answer a chat line, and it drops some lines with no
// answer at all.
const ANSWER_WAIT: Duration = Duration::from_secs(3);

// Guild chat is instant messaging, so a chat line or a guild command that someone waits for
// never goes after this long in the queue.
const LINE_AGE_LIMIT: Duration = Duration::from_secs(15);

// Hypixel takes an ending of one sign for said after one line, and it compares a line with
// about the last three.
const REPEAT_SIGNS: [&str; 3] = [".", ",", "'"];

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
    // What Discord shows of an answer, once the queue is done with its line.
    post: Option<AnswerPost>,
    // A command reply or a part of a Discord message, which Hypixel can call a repeat of one of
    // the last lines, such as a second !online or "gg" in a row. It goes again once, with a row
    // of one sign at its end.
    goes_again: bool,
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
    lost_replies: LostReplies,
    // Each repeated line gets the next sign, so the next one is no repeat either.
    repeat_marks: usize,
    // The time of the event that the core handles, which names that event.
    event: Option<Instant>,
    next_id: u64,
    // The posts of the answers whose lines the queue is done with, which the core takes.
    answer_posts: Vec<AnswerPost>,
}

impl SendQueue {
    pub(super) fn event(&mut self, now: Instant) {
        self.event = Some(now);
    }

    pub(super) fn answer_posts(&mut self) -> Vec<AnswerPost> {
        std::mem::take(&mut self.answer_posts)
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
            post: None,
            goes_again: false,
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

    pub(super) fn push_reply(&mut self, chat: Chat, line: GameLine, post: Option<AnswerPost>) {
        let line = Line {
            post,
            goes_again: true,
            ..self.line(chat.chat_prefix(), Sort::Chat, line)
        };
        self.push_back(line);
    }

    pub(super) fn push_message(&mut self, origin: Origin, parts: Vec<GameLine>) {
        let count = parts.len();
        for (index, text) in parts.into_iter().enumerate() {
            let line = Line {
                origin: Some(origin),
                last_part: index + 1 == count,
                goes_again: true,
                ..self.line(origin.chat.chat_prefix(), Sort::Chat, text)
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
        self.answer_posts.extend(line.post);
        self.late_answers.remember(UnansweredLine {
            text: line.text,
            origin: line.origin,
            last_part: line.last_part,
            error,
            sent,
            given_up: now,
        });
        self.lose_message(line.origin, LostReason::NoAnswer, error, now)
    }

    // Hypixel answers no line of a lost connection.
    pub(super) fn connection_lost(&mut self, error: ReactionEmoji, now: Instant) -> Vec<Action> {
        self.late_answers.clear();
        let Some(InFlight { line, .. }) = self.in_flight.take_if(|sent| sent.answer_due.is_some())
        else {
            return Vec::new();
        };
        self.answer_posts.extend(line.post);
        self.lose_message(line.origin, LostReason::Disconnected, error, now)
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
        self.unsent(late, LostReason::TooOld, error, now)
    }

    pub(super) fn next(&mut self, now: Instant) -> Option<Sent> {
        if self
            .last_send
            .is_some_and(|last| now.duration_since(last) < SEND_INTERVAL)
            || self.chat_line_in_flight()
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

    fn line_in_flight(&self) -> bool {
        self.in_flight.is_some()
    }

    pub(super) fn chat_line_in_flight(&self) -> bool {
        (self.in_flight.as_ref()).is_some_and(|sent| sent.answer_due.is_some())
    }

    fn set_text_in_flight(&mut self, text: GameLine) {
        if let Some(sent) = &mut self.in_flight {
            sent.line.text = text;
        }
    }

    // Hypixel answers in order, so a guild command that went out longer than the answer wait ago
    // got its answer, read or not, once a later line went out.
    pub(super) fn may_get_answer(&self, sent: Instant, now: Instant) -> bool {
        now < sent + ANSWER_WAIT || self.last_send.is_none_or(|last| last <= sent)
    }

    // The line in flight goes again first, once, and a second refusal fails it.
    fn line_refused_for_speed(&mut self, error: ReactionEmoji, now: Instant) -> Vec<Action> {
        let Some(InFlight { mut line, .. }) = self.in_flight.take() else {
            return Vec::new();
        };
        if line.retried {
            self.answer_posts.extend(line.post);
            return self.lose_message(line.origin, LostReason::TooFast, error, now);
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

    // The bridge account's own line came back from the game.
    pub(super) fn delivered(&mut self, chat: Chat, text: &str, now: Instant) -> Vec<Action> {
        let shown = GameLine::in_chat(chat, text);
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
        self.answer_posts.extend(line.post);
        let relayed = (line.origin).and_then(|origin| origin.relayed(line.last_part));
        relayed.into_iter().collect()
    }

    // The rest of a rejected message is dropped. A repeated reply goes again once, and so does a
    // repeated part of a message, which the parts after it follow.
    pub(super) fn rejected(
        &mut self,
        repeat: bool,
        error: ReactionEmoji,
        now: Instant,
    ) -> Rejected {
        let Some(InFlight { mut line, .. }) = self.in_flight.take() else {
            return Rejected {
                actions: Vec::new(),
            };
        };
        if repeat
            && line.goes_again
            && let Some(with_ending) = self.with_ending(&line)
        {
            let repeat = Line {
                origin: line.origin,
                last_part: line.last_part,
                post: line.post.take(),
                written: line.written,
                ..self.line(line.kind, line.sort, with_ending)
            };
            self.push_front(repeat);
            return Rejected {
                actions: Vec::new(),
            };
        }
        self.answer_posts.extend(line.post);
        let reason = if repeat {
            LostReason::Repeat
        } else {
            LostReason::Refused
        };
        Rejected {
            actions: self.lose_message(line.origin, reason, error, now),
        }
    }

    // None for a part of a message that has no room for the ending, because no text of a member
    // is cut for it.
    fn with_ending(&mut self, line: &Line) -> Option<GameLine> {
        let sign = REPEAT_SIGNS[self.repeat_marks % REPEAT_SIGNS.len()];
        // Hypixel refuses a line that is similar to one of the last lines, and a longer line
        // needs a longer ending. In a live test, an ending of 0.18 of the line's length passed
        // at each length, and half of that did not.
        let length = line.text.text_after(line.kind).chars().count();
        let count = (length * 18).div_ceil(100) + 1;
        let ending = format!(" {}", sign.repeat(count));
        let with_ending = match line.origin {
            Some(_) => line.text.with_ending_in_part(&ending)?,
            None => line.text.with_mark(&ending),
        };
        self.repeat_marks += 1;
        Some(with_ending)
    }

    // The rest of a failed message never goes.
    fn lose_message(
        &mut self,
        origin: Option<Origin>,
        reason: LostReason,
        error: ReactionEmoji,
        now: Instant,
    ) -> Vec<Action> {
        let Some(origin) = origin else {
            return Vec::new();
        };
        self.lines.retain(|line| line.origin != Some(origin));
        self.lost_replies.lost(origin, reason, error, now)
    }

    // Queued messages never reach the game, so their senders learn it. A message whose last line is
    // on its way does not count as lost, because nobody knows whether it arrives.
    pub(super) fn drop_all(&mut self, error: ReactionEmoji, now: Instant) -> Vec<Action> {
        let on_its_way = self
            .in_flight
            .as_mut()
            .and_then(|sent| sent.line.post.take());
        self.answer_posts.extend(on_its_way);
        let queued = std::mem::take(&mut self.lines);
        self.unsent(queued, LostReason::Stopping, error, now)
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
        now: Instant,
    ) -> Vec<Action> {
        let mut origins: Vec<Origin> = Vec::new();
        for line in lines {
            self.answer_posts.extend(line.post);
            if let Some(origin) = line.origin
                && !origins.contains(&origin)
            {
                origins.push(origin);
            }
        }
        // An earlier part can still wait for its answer, which must not lose the message again.
        if let Some(sent) = &mut self.in_flight {
            sent.line.origin.take_if(|origin| origins.contains(origin));
        }
        (origins.into_iter())
            .flat_map(|origin| self.lost_replies.lost(origin, reason, error, now))
            .collect()
    }
}

impl Core {
    // Hypixel answers in order, so the refusal belongs to the oldest guild command that waits for
    // its answer, or else to the last line.
    pub(super) fn refused_for_speed(
        &mut self,
        rejection: Rejection,
        line: ClassifiedLine,
        now: Instant,
    ) -> Vec<Action> {
        let command = (self.runner.went_out())
            .find(|&(_, sent)| self.send_queue.may_get_answer(sent, now))
            .map(|(command, _)| command);
        let Some(command) = command else {
            if !self.send_queue.line_in_flight() {
                return self.unhandled.came(line, now).into_iter().collect();
            }
            let error = self.mark_reaction(Mark::Error);
            let mut actions = self.send_queue.line_refused_for_speed(error, now);
            actions.extend(self.answer_posts(now));
            return actions;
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
        actions.extend(self.answer_posts(now));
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
