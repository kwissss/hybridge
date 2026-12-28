use std::time::{Duration, Instant};

use super::game_answers::AfterLine;
use super::in_game::GameLine;
use super::lost_messages::Origin;
use super::reactions::{ReactionLine, ReactionLineOutcome};
use super::{Action, LostReason};

// Guild chat is instant messaging, so a chat line or a guild command that someone waits for
// never goes after this long in the queue.
const LINE_AGE_LIMIT: Duration = Duration::from_secs(15);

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
    // A line that the runner does not know, such as `limbo` or a raw line.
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
    // Hypixel refused it for speed once, so a second refusal fails it.
    pub(super) retried: bool,
    pub(super) went_out: bool,
}

impl Line {
    pub(super) fn late(&self, now: Instant) -> bool {
        self.written
            .is_some_and(|written| now.duration_since(written) >= LINE_AGE_LIMIT)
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
