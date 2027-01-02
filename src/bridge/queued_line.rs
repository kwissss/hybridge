use std::time::{Duration, Instant};

use super::game_answers::AfterLine;
use super::in_game::GameLine;
use super::lost_messages::Origin;
use super::reactions::{ReactionLine, ReactionLineOutcome};
use super::runner::Retry;
use super::send_queue::SendQueue;
use super::{Action, Chat, LostReason};

// Guild chat is instant messaging, so a chat line or a guild command that someone waits for
// never goes after this long. The time counts from when the bridge got it, or for a message that
// Discord sent again, from when its author wrote it.
pub(super) const LINE_AGE_LIMIT: Duration = Duration::from_secs(15);

// Hypixel's answer to this line shows at once whether the bridge account can speak.
const ONLINE_LINE: &str = "gc Bridge is online.";

// Turns guild chat on when it is off for the bridge account, and off when it is on.
pub(super) const GUILD_CHAT_TOGGLE: &str = "g toggle";

// One queued line, which another line with the same text is not.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct LineId(pub(super) u64);

// What Hypixel answers a line with.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Sort {
    // A line in guild chat or officer chat, which Hypixel shows back or rejects.
    Chat,
    // The online line, which shows whether the account can speak. No person waits for it, so
    // it waits for the connection however long it takes.
    Probe,
    // A guild command or a guild read, whose line the runner keeps once it went out.
    Command,
    // A line that moves the account or opens a menu, such as `limbo`.
    Move,
    // Another line that the runner does not know, such as a raw line.
    Other,
}

impl Sort {
    // Hypixel shows only these back or rejects them.
    pub(super) fn is_chat(self) -> bool {
        matches!(self, Sort::Chat | Sort::Probe)
    }
}

pub(super) struct Line {
    pub(super) id: LineId,
    // What the line is, for the trace of its send, such as `gc` or `g kick`.
    pub(super) kind: &'static str,
    pub(super) sort: Sort,
    pub(super) text: GameLine,
    pub(super) origin: Option<Origin>,
    pub(super) last_part: bool,
    // What follows once the queue is done with the line.
    pub(super) after: Option<AfterLine>,
    pub(super) reaction: Option<ReactionLine>,
    // A command reply, a reaction line, or a part of a Discord message, which Hypixel can call a repeat of one of
    // the last lines, such as a second !online or "gg" in a row. It goes again once, with a row
    // of one sign at its end.
    pub(super) goes_again: bool,
    // The time of the event that first queued the line, which a second try keeps.
    pub(super) written: Option<Instant>,
    // How old the Discord message of the line was at that event.
    pub(super) age: Duration,
    // Hypixel refused it for speed once, so a second refusal fails it.
    pub(super) retried: bool,
    pub(super) went_out: bool,
    // A line that goes first, or an officer's. These lines stand together at the front.
    pub(super) ahead: bool,
}

impl Line {
    pub(super) fn late(&self, now: Instant) -> bool {
        self.written
            .is_some_and(|written| now.duration_since(written) + self.age >= LINE_AGE_LIMIT)
    }

    // What became of a reaction line that the queue is done with.
    pub(super) fn reaction_done(&self, lost: Option<LostReason>, now: Instant) -> Option<Action> {
        let line = self.reaction.as_ref()?;
        Some(Action::ReactionLineDone(ReactionLineOutcome {
            message: line.message,
            chat: line.chat,
            lost,
            reactions: line.reactions,
            second_try: self.retried || !self.goes_again,
            since_first: now.duration_since(line.first),
        }))
    }
}

impl SendQueue {
    fn new_id(&mut self) -> LineId {
        self.next_id += 1;
        LineId(self.next_id)
    }

    pub(super) fn line(&mut self, kind: &'static str, sort: Sort, text: GameLine) -> Line {
        Line {
            id: self.new_id(),
            kind,
            sort,
            text,
            origin: None,
            last_part: true,
            after: None,
            reaction: None,
            goes_again: false,
            written: self.event,
            age: Duration::ZERO,
            retried: false,
            went_out: false,
            ahead: false,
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

    pub(super) fn push_command(
        &mut self,
        kind: &'static str,
        line: GameLine,
        by_officer: bool,
    ) -> LineId {
        let line = self.line(kind, Sort::Command, line);
        if by_officer {
            self.push_for_officer(line)
        } else {
            self.push_back(line)
        }
    }

    // Behind the lines that go first and the officers' lines that wait already.
    fn push_for_officer(&mut self, mut line: Line) -> LineId {
        let id = line.id;
        line.ahead = true;
        let place = self.lines.partition_point(|line| line.ahead);
        self.lines.insert(place, line);
        id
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
        self.push_for_officer(line)
    }

    pub(super) fn push_chat(&mut self, chat: Chat, line: GameLine) {
        let line = self.line(chat.chat_prefix(), Sort::Chat, line);
        self.push_back(line);
    }

    pub(super) fn push_reply(&mut self, chat: Chat, line: GameLine, after: Option<AfterLine>) {
        let line = Line {
            after,
            goes_again: true,
            ..self.line(chat.chat_prefix(), Sort::Chat, line)
        };
        self.push_back(line);
    }

    pub(super) fn push_message(&mut self, origin: Origin, parts: Vec<GameLine>, age: Duration) {
        let count = parts.len();
        for (index, text) in parts.into_iter().enumerate() {
            let line = Line {
                origin: Some(origin),
                last_part: index + 1 == count,
                goes_again: true,
                age,
                ..self.line(origin.chat.chat_prefix(), Sort::Chat, text)
            };
            self.push_back(line);
        }
    }

    pub(super) fn push_reaction(&mut self, chat: Chat, line: GameLine, reaction: ReactionLine) {
        let line = Line {
            reaction: Some(reaction),
            goes_again: true,
            ..self.line(chat.chat_prefix(), Sort::Chat, line)
        };
        self.reaction_lines.push_back(line);
    }

    // Ahead of everything that waits.
    pub(super) fn push_front(&mut self, mut line: Line) -> LineId {
        let id = line.id;
        line.ahead = true;
        self.lines.push_front(line);
        id
    }

    pub(super) fn push_command_first(&mut self, kind: &'static str, line: GameLine) -> LineId {
        let line = self.line(kind, Sort::Command, line);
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

    pub(super) fn push_toggle_first(&mut self) {
        self.push_probe_first();
        self.push_fixed_first(GUILD_CHAT_TOGGLE);
    }

    // A fixed line, such as `limbo`, is its own kind.
    pub(super) fn push_fixed_first(&mut self, line: &'static str) -> LineId {
        let line = self.line(line, Sort::Move, GameLine::fixed(line));
        self.push_front(line)
    }

    // The runner gives a guild command's line back, which goes again first.
    pub(super) fn retry_command(&mut self, id: LineId, retry: Retry) {
        let line = Line {
            id,
            written: retry.written,
            ..self.line(retry.kind, Sort::Command, retry.line)
        };
        self.push_front(line);
    }
}
