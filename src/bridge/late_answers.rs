use std::time::{Duration, Instant};

use super::in_game::GameLine;
use super::lost_messages::Origin;
use super::{Action, ReactionEmoji};

// How long after the bridge gave up on a line its answer still counts.
const MEMORY: Duration = Duration::from_secs(30);

// A chat line that got no answer in time.
pub(super) struct UnansweredLine {
    pub(super) text: GameLine,
    pub(super) origin: Option<Origin>,
    pub(super) last_part: bool,
    // The emoji of the reaction that the message got, because the error mark can change later.
    pub(super) error: ReactionEmoji,
    pub(super) sent: Instant,
    pub(super) given_up: Instant,
}

impl UnansweredLine {
    fn answered(self, now: Instant) -> Vec<Action> {
        let Some(Origin { message, chat }) = self.origin else {
            return Vec::new();
        };
        let late = Action::AnsweredLate {
            message,
            after: now.duration_since(self.sent),
        };
        // The parts after it never went, so the message stays lost.
        if !self.last_part {
            return vec![late];
        }
        vec![
            message.take_back(self.error),
            Action::RelayedToGame(chat),
            late,
        ]
    }
}

// The lines that the bridge gave up on, oldest first.
#[derive(Default)]
pub(super) struct LateAnswers(Vec<UnansweredLine>);

impl LateAnswers {
    pub(super) fn remember(&mut self, line: UnansweredLine) {
        self.forget_old(line.given_up);
        self.0.push(line);
    }

    // The answer to the oldest line with this text, or None when no line has it.
    pub(super) fn answered(&mut self, shown: &str, now: Instant) -> Option<Vec<Action>> {
        self.forget_old(now);
        let at = (self.0.iter()).position(|line| line.text.sent() == shown)?;
        Some(self.0.remove(at).answered(now))
    }

    fn forget_old(&mut self, now: Instant) {
        (self.0).retain(|line| now.duration_since(line.given_up) < MEMORY);
    }

    pub(super) fn clear(&mut self) {
        self.0.clear();
    }
}
