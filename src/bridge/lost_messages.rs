use super::{Chat, MessageRef};

// A Discord message that did not reach the game.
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
