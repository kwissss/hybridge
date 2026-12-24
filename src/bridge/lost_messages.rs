use super::{Action, Chat, MessageRef, ReactionEmoji};

// The Discord message that a line is a part of, and the chat that it goes to.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Origin {
    pub(super) message: MessageRef,
    pub(super) chat: Chat,
}

impl Origin {
    pub(super) fn lost(self, reason: LostReason, error: ReactionEmoji) -> [Action; 2] {
        let Origin { message, chat } = self;
        let lost = LostMessage {
            message,
            chat,
            reason,
        };
        [message.react(error), Action::MessageLost(lost)]
    }

    // The game showed a line of the message. The message counts once, with its last part. When the
    // bridge gave up on an earlier part, the parts after it never went, so the message stays lost.
    pub(super) fn relayed(self, last_part: bool) -> Option<Action> {
        last_part.then_some(Action::RelayedToGame(self.chat))
    }
}

// A Discord message that the bridge gave up on. When only Hypixel's answer is missing, the game can
// still show it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LostMessage {
    pub message: MessageRef,
    pub chat: Chat,
    pub reason: LostReason,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LostReason {
    Repeat,
    // Hypixel refused a line for speed twice.
    TooFast,
    Refused,
    NoAnswer,
    TooOld,
    // The connection to Hypixel was lost while a line was on its way.
    Disconnected,
    Stopping,
}

impl LostReason {
    // The names label a metric and log lines, so a new name breaks dashboards and alerts.
    pub fn name(self) -> &'static str {
        match self {
            LostReason::Repeat => "repeat",
            LostReason::TooFast => "too_fast",
            LostReason::Refused => "refused",
            LostReason::NoAnswer => "no_answer",
            LostReason::TooOld => "too_old",
            LostReason::Disconnected => "disconnected",
            LostReason::Stopping => "stopping",
        }
    }
}
